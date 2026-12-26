use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

use rquickjs::{
    Coerced, Context, Ctx, Error, Exception, Function, Module, Object, Runtime, WriteOptions,
    allocator::{Allocator, RustAllocator},
    context::intrinsic,
    prelude::{Opt, Rest},
};
use serde::Serialize;
use serde_json::{Map, Value, json};

use super::{
    AnswerMethod, InvalidReference, Limits, LookupError, MAX_LOG_OPS, OperationLookup, SandboxError,
};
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

type LookupErrorSlot = Rc<RefCell<Option<LookupError>>>;

// QuickJS counts its memory by what the platform's malloc says it handed
// out, plus an overhead that differs between Apple's platforms and the
// rest, and collects garbage when that count passes a threshold: a rule
// could run out of memory on one phone and not on another. So QuickJS is
// given no limit and never collects on its own, and this allocator refuses
// what goes over `left`, counting the bytes QuickJS asks for, rounded as
// `RustAllocator` rounds them: the same on every device.
struct Budgeted {
    left: usize,
}

impl Budgeted {
    fn take(&mut self, allocated: *mut u8) -> *mut u8 {
        if allocated.is_null() {
            return allocated;
        }
        // SAFETY: `allocated` was just handed out by `RustAllocator`.
        let size = unsafe { RustAllocator::usable_size(allocated) };
        if size > self.left {
            // SAFETY: as above, and nobody else has it yet.
            unsafe { RustAllocator.dealloc(allocated) };
            return std::ptr::null_mut();
        }
        self.left -= size;
        allocated
    }
}

// SAFETY: every pointer comes from `RustAllocator` and goes back to it.
unsafe impl Allocator for Budgeted {
    fn alloc(&mut self, size: usize) -> *mut u8 {
        let allocated = RustAllocator.alloc(size);
        self.take(allocated)
    }

    fn calloc(&mut self, count: usize, size: usize) -> *mut u8 {
        let allocated = RustAllocator.calloc(count, size);
        self.take(allocated)
    }

    unsafe fn dealloc(&mut self, ptr: *mut u8) {
        // SAFETY: the caller hands back what this allocator gave.
        unsafe {
            self.left += RustAllocator::usable_size(ptr);
            RustAllocator.dealloc(ptr);
        }
    }

    unsafe fn realloc(&mut self, ptr: *mut u8, new_size: usize) -> *mut u8 {
        // Always moved, so the old and the new are both counted for a
        // moment, whatever the platform's realloc could do in place.
        let moved = self.alloc(new_size);
        if ptr.is_null() || moved.is_null() {
            return moved;
        }
        // SAFETY: the caller hands back what this allocator gave, and
        // `moved` is a fresh allocation of at least `new_size` bytes.
        unsafe {
            let kept = RustAllocator::usable_size(ptr).min(new_size);
            std::ptr::copy_nonoverlapping(ptr, moved, kept);
            self.dealloc(ptr);
        }
        moved
    }

    unsafe fn usable_size(ptr: *mut u8) -> usize {
        // SAFETY: the caller hands over what this allocator gave.
        unsafe { RustAllocator::usable_size(ptr) }
    }
}

fn budgeted_runtime(memory_bytes: usize) -> Result<Runtime, SandboxError> {
    let runtime = Runtime::new_with_alloc(Budgeted { left: memory_bytes })
        .map_err(|error| SandboxError::Threw(error.to_string()))?;
    runtime.set_gc_threshold(usize::MAX);
    Ok(runtime)
}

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

#[derive(Clone, Copy)]
enum RanOutOf {
    Steps,
    Time,
}

/// Runs `body` in a fresh runtime held to `limits`, telling the limits
/// running out apart from what the module threw.
fn in_fresh_runtime<T>(
    limits: Limits,
    stopped: &LookupErrorSlot,
    body: impl for<'js> FnOnce(&Ctx<'js>) -> rquickjs::Result<T>,
) -> Result<T, SandboxError> {
    // A fresh runtime per call: nothing a module keeps in memory survives
    // into the next call, and the step count always starts from zero.
    let runtime = budgeted_runtime(limits.memory_bytes)?;
    let context = Context::custom::<CallIntrinsics>(&runtime)
        .map_err(|error| SandboxError::Threw(error.to_string()))?;

    let ran_out_of = Rc::new(Cell::new(None));
    runtime.set_interrupt_handler(Some(Box::new({
        let ran_out_of = ran_out_of.clone();
        let stopped = stopped.clone();
        let mut steps_left = limits.steps;
        move || {
            // A rule that catches what a lookup with no operation
            // throws is stopped all the same, which it can't catch.
            if stopped.borrow().is_some() {
                return true;
            }
            if steps_left == 0 {
                ran_out_of.set(Some(RanOutOf::Steps));
                return true;
            }
            if limits
                .deadline
                .is_some_and(|deadline| deadline <= Instant::now())
            {
                ran_out_of.set(Some(RanOutOf::Time));
                return true;
            }
            steps_left -= 1;
            false
        }
    })));

    context.with(|ctx| {
        body(&ctx).map_err(|error| {
            match ran_out_of.get() {
                Some(RanOutOf::Steps) => return SandboxError::OutOfSteps,
                Some(RanOutOf::Time) => return SandboxError::OutOfTime,
                None => {}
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
    context: &dyn OperationLookup,
    limits: Limits,
) -> Result<Result<Value, SandboxError>, LookupError> {
    // SAFETY: rquickjs only accepts host functions that could outlive this
    // call, but the runtime that owns them is dropped before it returns.
    let context: &'static dyn OperationLookup = unsafe { std::mem::transmute(context) };
    let stopped = LookupErrorSlot::default();
    let returned = in_fresh_runtime(limits, &stopped, |ctx| {
        run(ctx, bytecode, function, args, |ctx| {
            ctx_object(ctx, ctx_values, context, &stopped)
        })
    });
    // Whatever the rule did after that lookup, it decided nothing.
    if let Some(unanswered) = stopped.take() {
        return Err(unanswered);
    }
    Ok(returned.and_then(|returned| returned.json(function)))
}

pub(super) fn call_with_methods(
    bytecode: &[u8],
    function: &str,
    args: &Value,
    methods: &[&'static str],
    answer: &AnswerMethod,
    limits: Limits,
) -> Result<Value, SandboxError> {
    // SAFETY: as in `call`.
    let answer: &'static AnswerMethod<'static> = unsafe { std::mem::transmute(answer) };
    let returned = in_fresh_runtime(limits, &LookupErrorSlot::default(), |ctx| {
        run(ctx, bytecode, function, args, |ctx| {
            let called = Object::new(ctx.clone())?;
            for &method in methods {
                called.set(method, host_function(ctx, method, answer)?)?;
            }
            Ok(called)
        })
    })?;
    returned.json(function)
}

/// A function that hands its arguments to `answer`, as JSON, and gives what
/// it answers.
fn host_function<'js>(
    ctx: &Ctx<'js>,
    method: &'static str,
    answer: &'static AnswerMethod<'static>,
) -> rquickjs::Result<Function<'js>> {
    Function::new(
        ctx.clone(),
        move |ctx: Ctx<'js>, given: Rest<rquickjs::Value<'js>>| {
            let args = given
                .0
                .into_iter()
                .map(|arg| json_of(&ctx, arg))
                .collect::<rquickjs::Result<Vec<Value>>>()?;
            match answer(method, args) {
                Ok(answered) => ctx.json_parse(answered.to_string()),
                Err(refusal) => Err(Exception::throw_message(&ctx, &refusal)),
            }
        },
    )
}

/// `null` for what JSON has no way to say.
fn json_of<'js>(ctx: &Ctx<'js>, value: rquickjs::Value<'js>) -> rquickjs::Result<Value> {
    let Some(json) = ctx.json_stringify(value)? else {
        return Ok(Value::Null);
    };
    serde_json::from_str(&json.to_string()?).map_err(|_| Error::Unknown)
}

/// Whether the module loads and exports `function`, without calling it.
pub(super) fn exports(bytecode: &[u8], function: &str, limits: Limits) -> Result<(), SandboxError> {
    let exported = in_fresh_runtime(limits, &LookupErrorSlot::default(), |ctx| {
        let module = evaluate(ctx, bytecode)?;
        let exported = module.get::<_, rquickjs::Value>(function)?;
        let Some(exported) = exported.as_function() else {
            return Ok(Exported::Not);
        };
        let made_by: Option<Object> = exported.get("constructor")?;
        let made_by: Option<String> = match made_by {
            Some(made_by) => made_by.get("name")?,
            None => None,
        };
        Ok(match made_by.as_deref() {
            Some("AsyncFunction" | "AsyncGeneratorFunction") => Exported::Async,
            _ => Exported::Function,
        })
    })?;
    match exported {
        Exported::Function => Ok(()),
        Exported::Not => Err(SandboxError::NotExported(function.to_string())),
        Exported::Async => Err(SandboxError::Async(function.to_string())),
    }
}

enum Exported {
    Function,
    Async,
    Not,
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
    // Made once the module is evaluated: when each is made counts in what a
    // rule may use, which must be the same on every device.
    ctx_argument: impl FnOnce(&Ctx<'js>) -> rquickjs::Result<Object<'js>>,
) -> rquickjs::Result<Returned> {
    let module = evaluate(ctx, bytecode)?;
    let function: Function = module.get(function)?;
    let args = ctx.json_parse(args.to_string())?;
    let returned: rquickjs::Value = function.call((args, ctx_argument(ctx)?))?;
    if is_thenable(&returned)? {
        return Ok(Returned::Promise);
    }
    json_of(ctx, returned).map(Returned::Json)
}

enum Returned {
    Json(Value),
    // What it resolves to would only be known once the rule had stopped.
    Promise,
}

impl Returned {
    fn json(self, function: &str) -> Result<Value, SandboxError> {
        match self {
            Returned::Json(json) => Ok(json),
            Returned::Promise => Err(SandboxError::Async(function.to_string())),
        }
    }
}

fn is_thenable(returned: &rquickjs::Value<'_>) -> rquickjs::Result<bool> {
    if returned.is_promise() {
        return Ok(true);
    }
    let Some(object) = returned.as_object() else {
        return Ok(false);
    };
    Ok(object.get::<_, rquickjs::Value>("then")?.is_function())
}

/// What `host` answers for what the rule named, unless it or an earlier
/// lookup of the same run gave no operation: then the rule is stopped, and
/// the first such answer kept.
fn look_up<'js, T: Serialize>(
    ctx: &Ctx<'js>,
    stopped: &LookupErrorSlot,
    named: Opt<Coerced<String>>,
    lookup: impl FnOnce(&OpHash) -> Result<T, LookupError>,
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
    host: &'static dyn OperationLookup,
    stopped: &LookupErrorSlot,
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
            move |ctx: Ctx<'js>, named: Opt<Coerced<String>>, n: Opt<rquickjs::Value<'js>>| {
                let max_ops =
                    n.0.and_then(|n| n.as_number())
                        .filter(|n| n.fract() == 0.0 && (1.0..=MAX_LOG_OPS as f64).contains(n));
                let Some(max_ops) = max_ops else {
                    return Err(Exception::throw_type(
                        &ctx,
                        &format!("getLog(hash, n) takes n, a whole number from 1 to {MAX_LOG_OPS}"),
                    ));
                };
                look_up(&ctx, &stopped, named, |hash| {
                    host.get_log(hash, max_ops as usize)
                })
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
