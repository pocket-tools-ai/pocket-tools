use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use rquickjs::{
    Coerced, Context, Ctx, Error, Exception, Function, Module, Object, Runtime, WriteOptions,
    context::intrinsic, prelude::Opt,
};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{InvalidReference, Limits, SandboxError, TopicContext, Unanswered};
use crate::OpHash;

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

type Stopped = Rc<RefCell<Option<Unanswered>>>;

pub(super) fn compile(source: &str) -> Result<Vec<u8>, SandboxError> {
    let runtime = Runtime::new().map_err(|error| SandboxError::Threw(error.to_string()))?;
    let context = Context::custom::<CompileIntrinsics>(&runtime)
        .map_err(|error| SandboxError::Threw(error.to_string()))?;
    context.with(|ctx| {
        Module::declare(ctx.clone(), "module.js", source)
            .and_then(|module| module.write(WriteOptions::default()))
            .map_err(|error| SandboxError::InvalidSource(thrown_message(&ctx, error)))
    })
}

/// Runs `body` in a fresh runtime held to `limits`, telling the limits
/// running out apart from what the module threw.
fn in_fresh_runtime<T>(
    limits: Limits,
    stopped: &Stopped,
    body: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<T>,
) -> Result<T, SandboxError> {
    // A fresh runtime per call: nothing a module keeps in memory survives
    // into the next call, and the step count always starts from zero.
    let runtime = Runtime::new().map_err(|error| SandboxError::Threw(error.to_string()))?;
    let context = Context::custom::<CallIntrinsics>(&runtime)
        .map_err(|error| SandboxError::Threw(error.to_string()))?;

    let ran_out_of_steps = Rc::new(Cell::new(false));
    runtime.set_interrupt_handler(Some(Box::new({
        let ran_out_of_steps = ran_out_of_steps.clone();
        let stopped = stopped.clone();
        let mut steps_left = limits.steps;
        move || {
            // A rule that catches what a lookup with no operation
            // throws is stopped all the same, which it can't catch.
            if stopped.borrow().is_some() {
                return true;
            }
            if steps_left == 0 {
                ran_out_of_steps.set(true);
                return true;
            }
            steps_left -= 1;
            false
        }
    })));
    runtime.set_memory_limit(limits.memory_bytes);

    context.with(|ctx| {
        body(&ctx).map_err(|error| {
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

pub(super) fn call(
    bytecode: &[u8],
    function: &str,
    args: &Value,
    ctx_values: &Map<String, Value>,
    context: &dyn TopicContext,
    limits: Limits,
) -> Result<Result<Value, SandboxError>, Unanswered> {
    // SAFETY: rquickjs only accepts host functions that could outlive this
    // call, but the runtime that owns them is dropped before it returns.
    let context: &'static dyn TopicContext = unsafe { std::mem::transmute(context) };
    let stopped = Stopped::default();
    let returned = in_fresh_runtime(limits, &stopped, |ctx| {
        run(ctx, bytecode, function, args, ctx_values, context, &stopped)
    });
    // Whatever the rule did after that lookup, it decided nothing.
    match stopped.take() {
        Some(unanswered) => Err(unanswered),
        None => Ok(returned),
    }
}

/// Whether the module loads and exports `function`, without calling it.
pub(super) fn exports(bytecode: &[u8], function: &str, limits: Limits) -> Result<(), SandboxError> {
    let exported = in_fresh_runtime(limits, &Stopped::default(), |ctx| {
        let module = evaluate(ctx, bytecode)?;
        Ok(module.get::<_, rquickjs::Value>(function)?.is_function())
    })?;
    if !exported {
        return Err(SandboxError::NotExported(function.to_string()));
    }
    Ok(())
}

fn evaluate<'js>(ctx: &Ctx<'js>, bytecode: &[u8]) -> rquickjs::Result<Object<'js>> {
    ctx.globals().get::<_, Object>("Math")?.remove("random")?;
    // SAFETY: the bytecode was written by this same engine in `compile`.
    let module = unsafe { Module::load(ctx.clone(), bytecode)? };
    let (module, evaluation) = module.eval()?;
    evaluation.finish::<()>()?;
    module.namespace()
}

fn run<'js>(
    ctx: &Ctx<'js>,
    bytecode: &[u8],
    function: &str,
    args: &Value,
    ctx_values: &Map<String, Value>,
    host: &'static dyn TopicContext,
    stopped: &Stopped,
) -> rquickjs::Result<Value> {
    let module = evaluate(ctx, bytecode)?;
    let function: Function = module.get(function)?;
    let args = ctx.json_parse(args.to_string())?;
    let lookups = ctx_object(ctx, ctx_values, host, stopped)?;
    let returned: rquickjs::Value = function.call((args, lookups))?;

    let Some(json) = ctx.json_stringify(returned)? else {
        return Ok(Value::Null);
    };
    serde_json::from_str(&json.to_string()?).map_err(|_| Error::Unknown)
}

/// What `host` answers for what the rule named, unless it or an earlier
/// lookup of the same run gave no operation: then the rule is stopped, and
/// the first such answer kept.
fn look_up<'js, T: Serialize>(
    ctx: &Ctx<'js>,
    stopped: &Stopped,
    named: Opt<Coerced<String>>,
    lookup: impl FnOnce(&OpHash) -> Result<T, Unanswered>,
) -> rquickjs::Result<rquickjs::Value<'js>> {
    if stopped.borrow().is_none() {
        let named = named
            .0
            .map_or_else(|| "undefined".to_string(), |named| named.0);
        let answer = match named.parse::<OpHash>() {
            Ok(hash) => lookup(&hash),
            Err(_) => Err(InvalidReference::NamesNoOp(named).into()),
        };
        match answer {
            Ok(answer) => return ctx.json_parse(json!(answer).to_string()),
            Err(unanswered) => *stopped.borrow_mut() = Some(unanswered),
        }
    }
    Err(Exception::throw_internal(
        ctx,
        "names no operation this device can answer with",
    ))
}

fn ctx_object<'js>(
    ctx: &Ctx<'js>,
    ctx_values: &Map<String, Value>,
    host: &'static dyn TopicContext,
    stopped: &Stopped,
) -> rquickjs::Result<Object<'js>> {
    let values_json = Value::Object(ctx_values.clone()).to_string();
    let lookups: Object = ctx.json_parse(values_json)?.get()?;
    lookups.set(
        "get",
        Function::new(ctx.clone(), {
            let stopped = stopped.clone();
            move |ctx: Ctx<'js>, named: Opt<Coerced<String>>| {
                look_up(&ctx, &stopped, named, |hash| host.get(hash))
            }
        })?,
    )?;
    lookups.set(
        "getLog",
        Function::new(ctx.clone(), {
            let stopped = stopped.clone();
            move |ctx: Ctx<'js>, named: Opt<Coerced<String>>, max_ops: Opt<u32>| {
                let max_ops = max_ops.0.unwrap_or(0) as usize;
                look_up(&ctx, &stopped, named, |hash| host.get_log(hash, max_ops))
            }
        })?,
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
