use super::{
    CtxOfOperation, EmptyTopic, InvalidReference, Limits, LookupError, MAX_LOG_OPS, MissingOp,
    OperationLookup, SandboxError, quickjs,
};
use serde_json::{Map, Value, json};

use crate::{Author, OpHash, RulesHash, WrittenOp};

const LIMITS: Limits = Limits {
    steps: 100,
    memory_bytes: 16 * 1024 * 1024,
    deadline: None,
};

fn call(source: &str, function: &str, args: Value) -> Result<Value, SandboxError> {
    call_with(source, function, args, &EmptyTopic, LIMITS)
}

fn call_with(
    source: &str,
    function: &str,
    args: Value,
    host: &dyn OperationLookup,
    limits: Limits,
) -> Result<Value, SandboxError> {
    call_missing(source, function, args, host, limits).expect("it names no missing operation")
}

fn call_missing(
    source: &str,
    function: &str,
    args: Value,
    host: &dyn OperationLookup,
    limits: Limits,
) -> Result<Result<Value, SandboxError>, LookupError> {
    let bytecode = match quickjs::compile(source) {
        Ok(bytecode) => bytecode,
        Err(error) => return Ok(Err(error)),
    };
    quickjs::call(
        &bytecode,
        function,
        &args,
        CtxOfOperation {
            values: &Map::new(),
            operations: host,
            translate: None,
        },
        limits,
    )
}

fn the_one_op() -> OpHash {
    OpHash::of(b"aa")
}

fn refused_op() -> OpHash {
    OpHash::of(b"refused")
}

fn missing_op() -> OpHash {
    OpHash::of(b"missing")
}

struct OneOpPast;

fn add_word(word: &str) -> WrittenOp {
    WrittenOp {
        author: Author::fictional("marta"),
        op_type: "add-word".to_string(),
        payload: json!({ "word": word }),
        blobs: Vec::new(),
        rules: RulesHash::of(b"rules"),
    }
}

impl OperationLookup for OneOpPast {
    fn get(&self, hash: &OpHash) -> Result<WrittenOp, LookupError> {
        match *hash {
            hash if hash == the_one_op() => Ok(add_word("poma")),
            hash if hash == refused_op() => Err(InvalidReference::NamesRejectedOp(hash).into()),
            hash => Err(MissingOp(hash).into()),
        }
    }

    fn get_log(&self, hash: &OpHash, max_ops: usize) -> Result<Vec<WrittenOp>, LookupError> {
        self.get(hash)?;
        let log = ["pa", "oli", "poma"];
        Ok(log[log.len().saturating_sub(max_ops)..]
            .iter()
            .map(|word| add_word(word))
            .collect())
    }
}

#[test]
fn returns_what_the_function_returns() {
    let source = "export function validate(op) { return op.payload.word.length > 0; }";
    assert_eq!(
        call(source, "validate", json!({ "payload": { "word": "poma" } })),
        Ok(json!(true))
    );
    assert_eq!(
        call(source, "validate", json!({ "payload": { "word": "" } })),
        Ok(json!(false))
    );
}

#[test]
fn returns_objects_and_null() {
    let source = "export function notify(op) { return op.silent ? null : { title: op.who }; }";
    assert_eq!(
        call(source, "notify", json!({ "who": "Marta" })),
        Ok(json!({ "title": "Marta" }))
    );
    assert_eq!(
        call(source, "notify", json!({ "silent": true })),
        Ok(Value::Null)
    );
}

#[test]
fn undefined_comes_back_as_null() {
    assert_eq!(
        call("export function notify() {}", "notify", json!({})),
        Ok(Value::Null)
    );
}

#[test]
fn reports_what_was_thrown() {
    let source = "export function validate() { throw new Error('no title'); }";
    assert_eq!(
        call(source, "validate", json!({})),
        Err(SandboxError::Threw("no title".to_string()))
    );
}

#[test]
fn a_missing_function_is_an_error() {
    let outcome = call("export const validate = 3;", "validate", json!({}));
    assert!(
        matches!(outcome, Err(SandboxError::Threw(_))),
        "{outcome:?}"
    );
}

#[test]
fn source_that_is_not_javascript_is_reported_as_such() {
    let outcome = call("export function validate( {", "validate", json!({}));
    assert!(
        matches!(outcome, Err(SandboxError::InvalidSource(_))),
        "{outcome:?}"
    );
}

#[test]
fn an_endless_loop_runs_out_of_steps() {
    let source = "export function validate() { for (;;) {} }";
    assert_eq!(
        call(source, "validate", json!({})),
        Err(SandboxError::OutOfSteps)
    );
}

#[test]
fn an_endless_loop_at_module_top_level_runs_out_of_steps() {
    let source = "for (;;) {} export function validate() { return true; }";
    assert_eq!(
        call(source, "validate", json!({})),
        Err(SandboxError::OutOfSteps)
    );
}

#[test]
fn running_out_of_steps_cannot_be_caught() {
    let source = "export function validate() { try { for (;;) {} } catch (e) { return true; } }";
    assert_eq!(
        call(source, "validate", json!({})),
        Err(SandboxError::OutOfSteps)
    );
}

#[test]
fn hoarding_memory_runs_out_of_memory() {
    let source = "export function validate() {
        const hoard = [];
        for (;;) hoard.push(new Array(1024).fill(7));
    }";
    let limits = Limits {
        steps: 1_000_000,
        memory_bytes: 4 * 1024 * 1024,
        deadline: None,
    };
    assert_eq!(
        call_with(source, "validate", json!({}), &EmptyTopic, limits),
        Err(SandboxError::OutOfMemory)
    );
}

#[test]
fn the_step_budget_gives_the_same_verdict_every_run() {
    let source = "export function validate() {
        let sum = 0;
        for (let i = 0; i < 250000; i++) sum += i;
        return sum > 0;
    }";
    let verdicts = || -> Vec<bool> {
        (0..80)
            .map(|steps| {
                let limits = Limits { steps, ..LIMITS };
                call_with(source, "validate", json!({}), &EmptyTopic, limits).is_ok()
            })
            .collect()
    };
    let first_run = verdicts();
    assert!(first_run.contains(&true) && first_run.contains(&false));
    assert_eq!(first_run, verdicts());
}

#[test]
fn the_memory_budget_gives_the_same_verdict_every_run() {
    let source = "export function validate() {
        const kept = [];
        for (let i = 0; i < 400; i++) kept.push(new Uint8Array(1000 + i));
        return kept.length > 0;
    }";
    let verdicts = || -> Vec<bool> {
        (0..60)
            .map(|step| {
                let limits = Limits {
                    steps: 1_000_000,
                    memory_bytes: 100_000 + step * 50_000,
                    deadline: None,
                };
                call_with(source, "validate", json!({}), &EmptyTopic, limits).is_ok()
            })
            .collect()
    };
    let first_run = verdicts();
    assert!(first_run.contains(&true) && first_run.contains(&false));
    assert_eq!(first_run, verdicts());
}

#[test]
fn async_rules_are_refused() {
    for source in [
        "export async function validate() { return true; }",
        "export function validate() { return Promise.resolve(true); }",
        "export function validate() { return { then(resolve) { resolve(true); } }; }",
    ] {
        assert_eq!(
            call(source, "validate", json!({})),
            Err(SandboxError::Async("validate".to_string())),
            "{source}"
        );
    }
    let bytecode = quickjs::compile("export async function validate() { return true; }").unwrap();
    assert_eq!(
        quickjs::check_exports_function(&bytecode, "validate", LIMITS),
        Err(SandboxError::Async("validate".to_string()))
    );
}

#[test]
fn get_log_takes_how_many_it_reads() {
    let payload = json!({ "payload": { "about": the_one_op() } });
    let reads = |n: &str| {
        let source = format!(
            "export function validate(op, ctx) {{ return ctx.getLog(op.payload.about{n}).length; }}"
        );
        call_with(&source, "validate", payload.clone(), &OneOpPast, LIMITS)
    };
    assert_eq!(reads(", 1"), Ok(json!(1)));
    assert_eq!(reads(&format!(", {MAX_LOG_OPS}")), Ok(json!(3)));
    for n in [
        "",
        ", 0",
        ", 2.5",
        ", '2'",
        &format!(", {}", MAX_LOG_OPS + 1),
    ] {
        assert!(
            matches!(reads(n), Err(SandboxError::Threw(_))),
            "{n}: {:?}",
            reads(n)
        );
    }
}

#[test]
fn nothing_survives_from_one_call_to_the_next() {
    let source = "let calls = 0; export function validate() { calls += 1; return calls; }";
    for _ in 0..3 {
        assert_eq!(call(source, "validate", json!({})), Ok(json!(1)));
    }
}

#[test]
fn there_is_no_clock_randomness_or_way_out() {
    let source = "export function ambient() {
        return {
            date: typeof Date,
            random: typeof Math.random,
            performance: typeof performance,
            fetch: typeof fetch,
            evaluate: (() => { try { return eval('1'); } catch (e) { return 'refused'; } })(),
            weakRef: typeof WeakRef,
        };
    }";
    assert_eq!(
        call(source, "ambient", json!({})),
        Ok(json!({
            "date": "undefined",
            "random": "undefined",
            "performance": "undefined",
            "fetch": "undefined",
            "evaluate": "refused",
            "weakRef": "undefined",
        }))
    );
}

#[test]
fn a_module_cannot_import_another() {
    let source = "import { x } from 'other'; export function validate() { return x; }";
    assert!(call(source, "validate", json!({})).is_err());
}

#[test]
fn lookups_reach_the_valid_operations() {
    let source = "export function validate(op, ctx) {
        return ctx.get(op.payload.about).payload.word + ':' + ctx.getLog(op.payload.about, 2).length;
    }";
    assert_eq!(
        call_with(
            source,
            "validate",
            json!({ "payload": { "about": the_one_op() } }),
            &OneOpPast,
            LIMITS
        ),
        Ok(json!("poma:2"))
    );
}

#[test]
fn naming_no_operation_it_may_read_stops_the_rule_with_why() {
    let payload = json!({ "payload": { "refused": refused_op() } });
    let stopped = |lookup: &str| {
        let source = format!("export function validate(op, ctx) {{ {lookup}; return true; }}");
        call_missing(&source, "validate", payload.clone(), &OneOpPast, LIMITS)
    };
    let refused = Err(InvalidReference::NamesRejectedOp(refused_op()).into());
    assert_eq!(stopped("ctx.get(op.payload.refused)"), refused);
    assert_eq!(stopped("ctx.getLog(op.payload.refused, 3)"), refused);
    let no_hash = Err(InvalidReference::NamesNoOp("not a hash".to_string()).into());
    assert_eq!(stopped("ctx.get('not a hash')"), no_hash);
    assert_eq!(stopped("ctx.getLog('not a hash', 3)"), no_hash);
    let absent = Err(InvalidReference::NamesNoOp("undefined".to_string()).into());
    assert_eq!(stopped("ctx.get(op.payload.absent)"), absent);
    assert_eq!(stopped("ctx.get()"), absent);
}

#[test]
fn looking_up_a_missing_operation_stops_the_rule_whatever_it_does_next() {
    let missing = json!({ "payload": { "missing": missing_op(), "other": OpHash::of(b"other") } });
    for source in [
        "export function validate(op, ctx) { return ctx.get(op.payload.missing) === null; }",
        "export function validate(op, ctx) { ctx.getLog(op.payload.missing, 2); return true; }",
        "export function validate(op, ctx) {
            try { ctx.get(op.payload.missing); } catch (e) { return true; }
        }",
        "export function validate(op, ctx) {
            try { ctx.get(op.payload.missing); } catch (e) {}
            try { ctx.get(op.payload.other); } catch (e) {}
            for (;;) {}
        }",
    ] {
        assert_eq!(
            call_missing(source, "validate", missing.clone(), &OneOpPast, LIMITS),
            Err(MissingOp(missing_op()).into()),
            "{source}"
        );
    }
}

#[test]
fn tells_whether_a_module_exports_a_function_without_calling_it() {
    let exports = |source: &str| {
        quickjs::compile(source)
            .and_then(|bytecode| quickjs::check_exports_function(&bytecode, "validate", LIMITS))
    };
    let rule = "export function validate(op, ctx) { return ctx.get(op.payload.recipe) !== null; }";
    assert_eq!(exports(rule), Ok(()));
    assert_eq!(
        exports("export const validate = 3;"),
        Err(SandboxError::NotExported("validate".to_string()))
    );
    assert_eq!(
        exports("export function check() {}"),
        Err(SandboxError::NotExported("validate".to_string()))
    );
    assert!(matches!(
        exports("export function validate("),
        Err(SandboxError::InvalidSource(_))
    ));
}

#[test]
fn ctx_carries_the_values_it_is_given() {
    let source = "export function notify(op, ctx) { return ctx.me === op.author; }";
    let mut ctx_values = Map::new();
    ctx_values.insert("me".to_string(), json!("marta"));
    let bytecode = quickjs::compile(source).unwrap();
    let returned = quickjs::call(
        &bytecode,
        "notify",
        &json!({ "author": "marta" }),
        CtxOfOperation {
            values: &ctx_values,
            operations: &EmptyTopic,
            translate: None,
        },
        LIMITS,
    );
    assert_eq!(returned, Ok(Ok(json!(true))));
}
