use std::{
    cell::Cell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
};

use rquickjs::{
    Context, Ctx, Error, Exception, Function, Module, Object, Runtime, WriteOptions,
    context::intrinsic,
};
use serde_json::{Map, Value};

use crate::{HostLookups, Limits, Sandbox, SandboxError};

type CompileIntrinsics = (
    intrinsic::Eval,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::Promise,
);

// No Date, Performance or WeakRef: a verdict must not depend on the clock or
// on when the garbage collector runs. No Eval either: a call only runs the
// bytecode it was handed.
type CallIntrinsics = (
    intrinsic::Json,
    intrinsic::MapSet,
    intrinsic::RegExpCompiler,
    intrinsic::RegExp,
    intrinsic::TypedArrays,
    intrinsic::Promise,
);

/// Parses each module once and reuses its bytecode: the same few files run
/// for every operation of a tool.
#[derive(Default)]
pub struct QuickJsSandbox {
    bytecode_by_source: Mutex<HashMap<String, Arc<Vec<u8>>>>,
}

impl QuickJsSandbox {
    fn bytecode(&self, source: &str) -> Result<Arc<Vec<u8>>, SandboxError> {
        let mut bytecode_by_source = self
            .bytecode_by_source
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(bytecode) = bytecode_by_source.get(source) {
            return Ok(bytecode.clone());
        }
        let bytecode = Arc::new(parse(source)?);
        bytecode_by_source.insert(source.to_string(), bytecode.clone());
        Ok(bytecode)
    }
}

fn parse(source: &str) -> Result<Vec<u8>, SandboxError> {
    let runtime = Runtime::new().map_err(|error| SandboxError::Threw(error.to_string()))?;
    let context = Context::custom::<CompileIntrinsics>(&runtime)
        .map_err(|error| SandboxError::Threw(error.to_string()))?;
    context.with(|ctx| {
        Module::declare(ctx.clone(), "module.js", source)
            .and_then(|module| module.write(WriteOptions::default()))
            .map_err(|error| SandboxError::InvalidSource(thrown_message(&ctx, error)))
    })
}

impl Sandbox for QuickJsSandbox {
    fn call(
        &self,
        source: &str,
        function: &str,
        args: &Value,
        ctx_values: &Map<String, Value>,
        host: &dyn HostLookups,
        limits: Limits,
    ) -> Result<Value, SandboxError> {
        let bytecode = self.bytecode(source)?;

        // A fresh runtime per call: nothing a module keeps in memory survives
        // into the next call, and the step count always starts from zero.
        let runtime = Runtime::new().map_err(|error| SandboxError::Threw(error.to_string()))?;
        let context = Context::custom::<CallIntrinsics>(&runtime)
            .map_err(|error| SandboxError::Threw(error.to_string()))?;

        let ran_out_of_steps = Rc::new(Cell::new(false));
        runtime.set_interrupt_handler(Some(Box::new({
            let ran_out_of_steps = ran_out_of_steps.clone();
            let mut steps_left = limits.steps;
            move || {
                if steps_left == 0 {
                    ran_out_of_steps.set(true);
                    return true;
                }
                steps_left -= 1;
                false
            }
        })));
        runtime.set_memory_limit(limits.memory_bytes);

        // SAFETY: rquickjs only accepts host functions that could outlive this
        // call, but the runtime that owns them is dropped before it returns.
        let host: &'static dyn HostLookups = unsafe { std::mem::transmute(host) };

        context.with(|ctx| {
            run(&ctx, &bytecode, function, args, ctx_values, host).map_err(|error| {
                if ran_out_of_steps.get() {
                    return SandboxError::OutOfSteps;
                }
                if is_out_of_memory(&ctx, &error) {
                    return SandboxError::OutOfMemory;
                }
                SandboxError::Threw(thrown_message(&ctx, error))
            })
        })
    }
}

fn run<'js>(
    ctx: &Ctx<'js>,
    bytecode: &[u8],
    function: &str,
    args: &Value,
    ctx_values: &Map<String, Value>,
    host: &'static dyn HostLookups,
) -> rquickjs::Result<Value> {
    ctx.globals().get::<_, Object>("Math")?.remove("random")?;

    // SAFETY: the bytecode was written by this same engine in `parse`.
    let module = unsafe { Module::load(ctx.clone(), bytecode)? };
    let (module, evaluation) = module.eval()?;
    evaluation.finish::<()>()?;

    let function: Function = module.get(function)?;
    let args = ctx.json_parse(args.to_string())?;
    let returned: rquickjs::Value = function.call((args, ctx_object(ctx, ctx_values, host)?))?;

    let Some(json) = ctx.json_stringify(returned)? else {
        return Ok(Value::Null);
    };
    serde_json::from_str(&json.to_string()?).map_err(|_| Error::Unknown)
}

fn ctx_object<'js>(
    ctx: &Ctx<'js>,
    ctx_values: &Map<String, Value>,
    host: &'static dyn HostLookups,
) -> rquickjs::Result<Object<'js>> {
    let values_json = Value::Object(ctx_values.clone()).to_string();
    let lookups: Object = ctx.json_parse(values_json)?.get()?;
    lookups.set(
        "get",
        Function::new(ctx.clone(), move |ctx: Ctx<'js>, hash: String| {
            match host.get(&hash) {
                Some(op) => ctx.json_parse(op.to_string()),
                None => Err(Exception::throw_message(
                    &ctx,
                    &format!("{hash} is not in this operation's causal past"),
                )),
            }
        })?,
    )?;
    lookups.set(
        "getLog",
        Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, hash: String, max_ops: u32| {
                ctx.json_parse(Value::Array(host.get_log(&hash, max_ops as usize)).to_string())
            },
        )?,
    )?;
    Ok(lookups)
}

fn is_out_of_memory(ctx: &Ctx<'_>, error: &Error) -> bool {
    match error {
        Error::Allocation => true,
        Error::Exception => {
            let thrown = ctx.catch();
            // QuickJS throws null when it cannot even allocate the error object.
            let out_of_memory = thrown.is_null()
                || thrown
                    .as_exception()
                    .and_then(Exception::message)
                    .is_some_and(|message| message == "out of memory");
            ctx.throw(thrown);
            out_of_memory
        }
        _ => false,
    }
}

fn thrown_message(ctx: &Ctx<'_>, error: Error) -> String {
    if !matches!(error, Error::Exception) {
        return error.to_string();
    }
    let thrown = ctx.catch();
    if let Some(message) = thrown.as_exception().and_then(Exception::message) {
        return message;
    }
    match ctx.json_stringify(thrown) {
        Ok(Some(json)) => json.to_string().unwrap_or_default(),
        _ => "an unprintable value".to_string(),
    }
}
