// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![forbid(unsafe_code)]

//! Deterministic Simulation Testing (DST) stress suite and baseline `--release`
//! benchmark harness for `ocl-lang`.
//!
//! - Uses deterministic `SplitMix64` PRNG across 8 seeds (`0x3901..=0x3908`).
//! - Evaluates >= 5,000 generated OCL expressions per seed (>= 40,000 total per pass).
//! - Validates every generated expression against an independent Rust semantic oracle.
//! - Verifies `Query<M>` repeatability across repeated `evaluate` calls.
//! - Verifies 100% bitwise `FNV-64` trace parity across two independent runs per seed
//!   using canonical object IDs (NEVER hashing `Object:{:p}` pointer addresses).

use std::collections::BTreeMap;
use std::fs;
use std::hint::black_box;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use ocl::{Metamodel, Ocl, OclBindable, OclValue};

const SEEDS: [u64; 8] = [
    0x3901, 0x3902, 0x3903, 0x3904, 0x3905, 0x3906, 0x3907, 0x3908,
];
const EXPRS_PER_SEED: usize = 5_000;

// ---------------------------------------------------------------------------
// Deterministic SplitMix64 PRNG and Canonical FNV-64 Hasher
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        debug_assert!(bound > 0);
        (self.next_u64() as usize) % bound
    }

    fn next_i64_range(&mut self, lo: i64, hi: i64) -> i64 {
        debug_assert!(lo <= hi);
        let span = (hi as i128 - lo as i128 + 1) as u64;
        let offset = (self.next_u64() % span) as i128;
        (lo as i128 + offset) as i64
    }

    fn next_bool(&mut self) -> bool {
        (self.next_u64() & 1) == 1
    }
}

#[derive(Clone, Copy, Debug)]
struct Fnv64(u64);

impl Fnv64 {
    const OFFSET_BASIS: u64 = 0xCBF2_9CE4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01B3;

    const fn new() -> Self {
        Self(Self::OFFSET_BASIS)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(Self::PRIME);
        }
    }

    fn write_u8(&mut self, v: u8) {
        self.write_bytes(&[v]);
    }

    fn write_u64(&mut self, v: u64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_i64(&mut self, v: i64) {
        self.write_bytes(&v.to_le_bytes());
    }

    fn write_str(&mut self, s: &str) {
        self.write_u64(s.len() as u64);
        self.write_bytes(s.as_bytes());
    }

    const fn finish(self) -> u64 {
        self.0
    }
}

/// Canonical FNV-64 hash of an `OclValue`.
///
/// Crucially, `OclValue::Object` is hashed using its semantic `(ocl_type_name, id)`
/// property rather than `Arc::as_ptr`, guaranteeing 100% cross-run bitwise determinism.
fn hash_ocl_value_canonical(val: &OclValue, h: &mut Fnv64) {
    match val {
        OclValue::Boolean(b) => {
            h.write_u8(1);
            h.write_u8(u8::from(*b));
        }
        OclValue::Integer(n) => {
            h.write_u8(2);
            h.write_i64(*n);
        }
        OclValue::Real(r) => {
            h.write_u8(3);
            let normalized = if *r == 0.0 { 0.0f64 } else { *r };
            h.write_u64(normalized.to_bits());
        }
        OclValue::String(s) => {
            h.write_u8(4);
            h.write_str(s);
        }
        OclValue::UnlimitedNatural(opt) => {
            h.write_u8(5);
            match opt {
                Some(v) => {
                    h.write_u8(1);
                    h.write_u64(*v);
                }
                None => h.write_u8(0),
            }
        }
        OclValue::Null => h.write_u8(6),
        OclValue::Invalid => h.write_u8(7),
        OclValue::Set(items) => {
            h.write_u8(8);
            hash_unordered_items(items, h);
        }
        OclValue::OrderedSet(items) => {
            h.write_u8(9);
            h.write_u64(items.len() as u64);
            for item in items {
                hash_ocl_value_canonical(item, h);
            }
        }
        OclValue::Bag(items) => {
            h.write_u8(10);
            hash_unordered_items(items, h);
        }
        OclValue::Sequence(items) => {
            h.write_u8(11);
            h.write_u64(items.len() as u64);
            for item in items {
                hash_ocl_value_canonical(item, h);
            }
        }
        OclValue::Tuple(map) => {
            h.write_u8(12);
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            h.write_u64(keys.len() as u64);
            for k in keys {
                h.write_str(k);
                hash_ocl_value_canonical(&map[k], h);
            }
        }
        OclValue::Object(obj) => {
            h.write_u8(13);
            h.write_str(obj.ocl_type_name());
            if let Some(id_val) = obj.get_property("id") {
                h.write_u8(1);
                hash_ocl_value_canonical(&id_val, h);
            } else {
                h.write_u8(0);
            }
        }
        OclValue::EnumLiteral { type_name, literal } => {
            h.write_u8(14);
            h.write_str(type_name);
            h.write_str(literal);
        }
    }
}

fn hash_unordered_items(items: &[OclValue], h: &mut Fnv64) {
    let mut item_hashes: Vec<u64> = items
        .iter()
        .map(|item| {
            let mut sub = Fnv64::new();
            hash_ocl_value_canonical(item, &mut sub);
            sub.finish()
        })
        .collect();
    item_hashes.sort_unstable();
    h.write_u64(item_hashes.len() as u64);
    for ih in item_hashes {
        h.write_u64(ih);
    }
}

fn single_value_fnv64(val: &OclValue) -> u64 {
    let mut h = Fnv64::new();
    hash_ocl_value_canonical(val, &mut h);
    h.finish()
}

// ---------------------------------------------------------------------------
// Minimal Metamodel & Domain Context Objects
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct StressMetamodel;

impl Metamodel for StressMetamodel {
    type Classifier = String;
    type Operation = String;
    type Property = String;

    fn get_classifier(&self, name: &str) -> Option<Self::Classifier> {
        Some(name.to_string())
    }

    fn get_properties(&self, _classifier: &Self::Classifier) -> Vec<Self::Property> {
        Vec::new()
    }

    fn get_operations(&self, _classifier: &Self::Classifier) -> Vec<Self::Operation> {
        Vec::new()
    }

    fn conforms_to(&self, subtype: &Self::Classifier, supertype: &Self::Classifier) -> bool {
        subtype == supertype || supertype == "OclAny"
    }

    fn property_type(&self, _property: &Self::Property) -> Self::Classifier {
        "OclAny".to_string()
    }

    fn operation_return_type(&self, _operation: &Self::Operation) -> Self::Classifier {
        "OclAny".to_string()
    }
}

#[derive(Clone, Copy)]
struct EmptyContext;

impl OclBindable for EmptyContext {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Null
    }

    fn get_property(&self, _name: &str) -> Option<OclValue> {
        None
    }

    fn ocl_type_name(&self) -> &'static str {
        "OclVoid"
    }
}

#[derive(Clone, Debug)]
struct OrderLine {
    id: String,
    amount: i64,
    qty: i64,
    taxable: bool,
    sku: String,
}

impl OclBindable for OrderLine {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(Arc::new(self.clone()))
    }

    fn get_property(&self, name: &str) -> Option<OclValue> {
        match name {
            "id" => Some(OclValue::String(self.id.clone())),
            "amount" => Some(OclValue::Integer(self.amount)),
            "qty" => Some(OclValue::Integer(self.qty)),
            "taxable" => Some(OclValue::Boolean(self.taxable)),
            "sku" => Some(OclValue::String(self.sku.clone())),
            _ => None,
        }
    }

    fn ocl_type_name(&self) -> &'static str {
        "OrderLine"
    }
}

#[derive(Clone, Debug)]
struct OrderRow {
    id: String,
    status: String,
    code: String,
    price: i64,
    qty: i64,
    discount: i64,
    is_vip: bool,
    region: Option<String>,
    lines: Vec<Arc<OrderLine>>,
}

impl OclBindable for OrderRow {
    fn to_ocl_value(&self) -> OclValue {
        OclValue::Object(Arc::new(self.clone()))
    }

    fn get_property(&self, name: &str) -> Option<OclValue> {
        match name {
            "id" => Some(OclValue::String(self.id.clone())),
            "status" => Some(OclValue::String(self.status.clone())),
            "code" => Some(OclValue::String(self.code.clone())),
            "price" => Some(OclValue::Integer(self.price)),
            "qty" => Some(OclValue::Integer(self.qty)),
            "discount" => Some(OclValue::Integer(self.discount)),
            "is_vip" => Some(OclValue::Boolean(self.is_vip)),
            "region" => Some(match &self.region {
                Some(r) => OclValue::String(r.clone()),
                None => OclValue::Null,
            }),
            "lines" => Some(OclValue::Sequence(
                self.lines
                    .iter()
                    .map(|l| OclValue::Object(Arc::clone(l) as Arc<dyn OclBindable>))
                    .collect(),
            )),
            _ => None,
        }
    }

    fn ocl_type_name(&self) -> &'static str {
        "Order"
    }
}

// ---------------------------------------------------------------------------
// Independent Rust Semantic Oracle & Structured OCL Expression Generator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq, Eq)]
enum OracleVal {
    Bool(bool),
    Int(i64),
    Str(String),
    Seq(Vec<Option<i64>>),
    Null,
    Invalid,
}

impl OracleVal {
    fn matches_ocl(&self, actual: &OclValue) -> bool {
        match (self, actual) {
            (Self::Bool(a), OclValue::Boolean(b)) => a == b,
            (Self::Int(a), OclValue::Integer(b)) => a == b,
            (Self::Str(a), OclValue::String(b)) => a == b,
            (Self::Seq(a), OclValue::Sequence(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b.iter()).all(|(x, y)| match (x, y) {
                        (Some(xv), OclValue::Integer(yv)) => xv == yv,
                        (None, OclValue::Null) => true,
                        _ => false,
                    })
            }
            (Self::Null, OclValue::Null) => true,
            (Self::Invalid, OclValue::Invalid) => true,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum ArithOp {
    Add,
    Sub,
    Mul,
    InfixDiv,
    MethodDiv,
    InfixMod,
    MethodMod,
}

#[derive(Clone, Copy, Debug)]
enum CmpOp {
    Eq,
    Ne,
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Clone, Copy, Debug)]
enum LogicOp {
    And,
    Or,
    Implies,
}

#[derive(Clone, Copy, Debug)]
enum StrRegexKind {
    AlphaLower,
    PrefixNum,
    Alternation,
    UpperCode,
}

impl StrRegexKind {
    const fn pattern(self) -> &'static str {
        match self {
            Self::AlphaLower => "[a-z]+",
            Self::PrefixNum => "ord-[0-9]+",
            Self::Alternation => "(alpha|beta|gamma)_[0-9]+",
            Self::UpperCode => "[A-Z]{3}-[0-9]{2}",
        }
    }

    /// Independent pure-Rust matcher (does not invoke `regex` crate).
    fn matches_oracle(self, s: &str) -> bool {
        let bytes = s.as_bytes();
        match self {
            Self::AlphaLower => !bytes.is_empty() && bytes.iter().all(u8::is_ascii_lowercase),
            Self::PrefixNum => {
                if let Some(rest) = s.strip_prefix("ord-") {
                    !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit())
                } else {
                    false
                }
            }
            Self::Alternation => {
                let rest = s
                    .strip_prefix("alpha_")
                    .or_else(|| s.strip_prefix("beta_"))
                    .or_else(|| s.strip_prefix("gamma_"));
                match rest {
                    Some(digits) => {
                        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
                    }
                    None => false,
                }
            }
            Self::UpperCode => {
                bytes.len() == 6
                    && bytes[0..3].iter().all(u8::is_ascii_uppercase)
                    && bytes[3] == b'-'
                    && bytes[4..6].iter().all(u8::is_ascii_digit)
            }
        }
    }
}

#[derive(Clone, Debug)]
enum IntExpr {
    Lit(i64),
    Null,
    Invalid,
    Var(String),
    Neg(Box<IntExpr>),
    Bin {
        op: ArithOp,
        left: Box<IntExpr>,
        right: Box<IntExpr>,
    },
    If {
        cond: Box<BoolExpr>,
        then_br: Box<IntExpr>,
        else_br: Box<IntExpr>,
    },
    Let {
        name: String,
        val: Box<IntExpr>,
        body: Box<IntExpr>,
    },
    SeqSize(Box<SeqExpr>),
    SeqSum(Box<SeqExpr>),
}

#[derive(Clone, Debug)]
enum BoolExpr {
    Lit(bool),
    Null,
    Invalid,
    Not(Box<BoolExpr>),
    Logic {
        op: LogicOp,
        left: Box<BoolExpr>,
        right: Box<BoolExpr>,
    },
    IntCmp {
        op: CmpOp,
        left: Box<IntExpr>,
        right: Box<IntExpr>,
    },
    StrCmp {
        op: CmpOp,
        left: Box<StrExpr>,
        right: Box<StrExpr>,
    },
    StrStartsWith {
        target: Box<StrExpr>,
        prefix: Box<StrExpr>,
    },
    StrEndsWith {
        target: Box<StrExpr>,
        suffix: Box<StrExpr>,
    },
    StrMatches {
        target: Box<StrExpr>,
        kind: StrRegexKind,
    },
    SeqIsEmpty(Box<SeqExpr>),
    SeqNotEmpty(Box<SeqExpr>),
    SeqIncludes {
        seq: Box<SeqExpr>,
        elem: Box<IntExpr>,
    },
    SeqExists {
        seq: Box<SeqExpr>,
        var: String,
        pred: Box<BoolExpr>,
    },
    SeqForAll {
        seq: Box<SeqExpr>,
        var: String,
        pred: Box<BoolExpr>,
    },
    If {
        cond: Box<BoolExpr>,
        then_br: Box<BoolExpr>,
        else_br: Box<BoolExpr>,
    },
    LetInt {
        name: String,
        val: Box<IntExpr>,
        body: Box<BoolExpr>,
    },
}

#[derive(Clone, Debug)]
enum StrExpr {
    Lit(String),
    Null,
    Invalid,
}

#[derive(Clone, Debug)]
enum SeqExpr {
    Lit(Vec<i64>),
    Range {
        start: i64,
        end: i64,
    },
    Select {
        src: Box<SeqExpr>,
        var: String,
        pred: Box<BoolExpr>,
    },
    Reject {
        src: Box<SeqExpr>,
        var: String,
        pred: Box<BoolExpr>,
    },
    Collect {
        src: Box<SeqExpr>,
        var: String,
        body: Box<IntExpr>,
    },
}

#[derive(Clone, Debug)]
enum GenExpr {
    Int(IntExpr),
    Bool(BoolExpr),
    Seq(SeqExpr),
}

impl IntExpr {
    fn to_ocl(&self) -> String {
        match self {
            Self::Lit(v) => {
                if *v < 0 {
                    format!("({v})")
                } else {
                    v.to_string()
                }
            }
            Self::Null => "null".to_string(),
            Self::Invalid => "invalid".to_string(),
            Self::Var(name) => name.clone(),
            Self::Neg(inner) => format!("(-({}))", inner.to_ocl()),
            Self::Bin { op, left, right } => {
                let l = left.to_ocl();
                let r = right.to_ocl();
                match op {
                    ArithOp::Add => format!("(({l}) + ({r}))"),
                    ArithOp::Sub => format!("(({l}) - ({r}))"),
                    ArithOp::Mul => format!("(({l}) * ({r}))"),
                    ArithOp::InfixDiv => format!("(({l}) div ({r}))"),
                    ArithOp::MethodDiv => format!("({l}).div({r})"),
                    ArithOp::InfixMod => format!("(({l}) mod ({r}))"),
                    ArithOp::MethodMod => format!("({l}).mod({r})"),
                }
            }
            Self::If {
                cond,
                then_br,
                else_br,
            } => format!(
                "(if {} then {} else {} endif)",
                cond.to_ocl(),
                then_br.to_ocl(),
                else_br.to_ocl()
            ),
            Self::Let { name, val, body } => {
                format!("(let {name} = {} in {})", val.to_ocl(), body.to_ocl())
            }
            Self::SeqSize(seq) => format!("({}->size())", seq.to_ocl()),
            Self::SeqSum(seq) => format!("({}->sum())", seq.to_ocl()),
        }
    }

    fn eval_oracle(&self, env: &mut BTreeMap<String, OracleVal>) -> OracleVal {
        match self {
            Self::Lit(v) => OracleVal::Int(*v),
            Self::Null => OracleVal::Null,
            Self::Invalid => OracleVal::Invalid,
            Self::Var(name) => env.get(name).cloned().unwrap_or(OracleVal::Invalid),
            Self::Neg(inner) => match inner.eval_oracle(env) {
                OracleVal::Int(v) => OracleVal::Int(-v),
                OracleVal::Null | OracleVal::Invalid => OracleVal::Invalid,
                _ => OracleVal::Invalid,
            },
            Self::Bin { op, left, right } => {
                let lv = left.eval_oracle(env);
                let rv = right.eval_oracle(env);
                match (lv, rv) {
                    (OracleVal::Int(a), OracleVal::Int(b)) => match op {
                        ArithOp::Add => OracleVal::Int(a + b),
                        ArithOp::Sub => OracleVal::Int(a - b),
                        ArithOp::Mul => OracleVal::Int(a * b),
                        ArithOp::InfixDiv | ArithOp::MethodDiv => {
                            if b == 0 {
                                OracleVal::Invalid
                            } else {
                                OracleVal::Int(a / b)
                            }
                        }
                        ArithOp::InfixMod | ArithOp::MethodMod => {
                            if b == 0 {
                                OracleVal::Invalid
                            } else {
                                OracleVal::Int(a % b)
                            }
                        }
                    },
                    _ => OracleVal::Invalid,
                }
            }
            Self::If {
                cond,
                then_br,
                else_br,
            } => match cond.eval_oracle(env) {
                OracleVal::Bool(true) => then_br.eval_oracle(env),
                OracleVal::Bool(false) => else_br.eval_oracle(env),
                _ => OracleVal::Invalid,
            },
            Self::Let { name, val, body } => {
                let bound = val.eval_oracle(env);
                let prev = env.insert(name.clone(), bound);
                let res = body.eval_oracle(env);
                if let Some(old) = prev {
                    env.insert(name.clone(), old);
                } else {
                    env.remove(name);
                }
                res
            }
            Self::SeqSize(seq) => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => OracleVal::Int(items.len() as i64),
                OracleVal::Invalid => OracleVal::Invalid,
                _ => OracleVal::Invalid,
            },
            Self::SeqSum(seq) => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut acc: i64 = 0;
                    for item in items {
                        match item {
                            Some(v) => acc += v,
                            None => return OracleVal::Invalid,
                        }
                    }
                    OracleVal::Int(acc)
                }
                OracleVal::Invalid => OracleVal::Invalid,
                _ => OracleVal::Invalid,
            },
        }
    }
}

impl StrExpr {
    fn to_ocl(&self) -> String {
        match self {
            Self::Lit(s) => format!("'{s}'"),
            Self::Null => "null".to_string(),
            Self::Invalid => "invalid".to_string(),
        }
    }

    fn eval_oracle(&self) -> OracleVal {
        match self {
            Self::Lit(s) => OracleVal::Str(s.clone()),
            Self::Null => OracleVal::Null,
            Self::Invalid => OracleVal::Invalid,
        }
    }
}

impl BoolExpr {
    fn to_ocl(&self) -> String {
        match self {
            Self::Lit(b) => if *b { "true" } else { "false" }.to_string(),
            Self::Null => "null".to_string(),
            Self::Invalid => "invalid".to_string(),
            Self::Not(inner) => format!("(not ({}))", inner.to_ocl()),
            Self::Logic { op, left, right } => {
                let sym = match op {
                    LogicOp::And => "and",
                    LogicOp::Or => "or",
                    LogicOp::Implies => "implies",
                };
                format!("(({}) {sym} ({}))", left.to_ocl(), right.to_ocl())
            }
            Self::IntCmp { op, left, right } => {
                format!(
                    "(({}) {} ({}))",
                    left.to_ocl(),
                    cmp_symbol(*op),
                    right.to_ocl()
                )
            }
            Self::StrCmp { op, left, right } => {
                format!(
                    "(({}) {} ({}))",
                    left.to_ocl(),
                    cmp_symbol(*op),
                    right.to_ocl()
                )
            }
            Self::StrStartsWith { target, prefix } => {
                format!("({}).startsWith({})", target.to_ocl(), prefix.to_ocl())
            }
            Self::StrEndsWith { target, suffix } => {
                format!("({}).endsWith({})", target.to_ocl(), suffix.to_ocl())
            }
            Self::StrMatches { target, kind } => {
                format!("({}).matches('{}')", target.to_ocl(), kind.pattern())
            }
            Self::SeqIsEmpty(seq) => format!("({}->isEmpty())", seq.to_ocl()),
            Self::SeqNotEmpty(seq) => format!("({}->notEmpty())", seq.to_ocl()),
            Self::SeqIncludes { seq, elem } => {
                format!("({}->includes({}))", seq.to_ocl(), elem.to_ocl())
            }
            Self::SeqExists { seq, var, pred } => {
                format!("({}->exists({var} | {}))", seq.to_ocl(), pred.to_ocl())
            }
            Self::SeqForAll { seq, var, pred } => {
                format!("({}->forAll({var} | {}))", seq.to_ocl(), pred.to_ocl())
            }
            Self::If {
                cond,
                then_br,
                else_br,
            } => format!(
                "(if {} then {} else {} endif)",
                cond.to_ocl(),
                then_br.to_ocl(),
                else_br.to_ocl()
            ),
            Self::LetInt { name, val, body } => {
                format!("(let {name} = {} in {})", val.to_ocl(), body.to_ocl())
            }
        }
    }

    fn eval_oracle(&self, env: &mut BTreeMap<String, OracleVal>) -> OracleVal {
        match self {
            Self::Lit(b) => OracleVal::Bool(*b),
            Self::Null => OracleVal::Null,
            Self::Invalid => OracleVal::Invalid,
            Self::Not(inner) => match inner.eval_oracle(env) {
                OracleVal::Bool(b) => OracleVal::Bool(!b),
                OracleVal::Null => OracleVal::Null,
                _ => OracleVal::Invalid,
            },
            Self::Logic { op, left, right } => {
                let lv = left.eval_oracle(env);
                match op {
                    LogicOp::And => match lv {
                        OracleVal::Bool(false) => OracleVal::Bool(false),
                        OracleVal::Bool(true) => right.eval_oracle(env),
                        OracleVal::Null => match right.eval_oracle(env) {
                            OracleVal::Bool(false) => OracleVal::Bool(false),
                            OracleVal::Invalid => OracleVal::Invalid,
                            _ => OracleVal::Null,
                        },
                        OracleVal::Invalid => match right.eval_oracle(env) {
                            OracleVal::Bool(false) => OracleVal::Bool(false),
                            _ => OracleVal::Invalid,
                        },
                        _ => OracleVal::Invalid,
                    },
                    LogicOp::Or => match lv {
                        OracleVal::Bool(true) => OracleVal::Bool(true),
                        OracleVal::Bool(false) => right.eval_oracle(env),
                        OracleVal::Null => match right.eval_oracle(env) {
                            OracleVal::Bool(true) => OracleVal::Bool(true),
                            OracleVal::Invalid => OracleVal::Invalid,
                            _ => OracleVal::Null,
                        },
                        OracleVal::Invalid => match right.eval_oracle(env) {
                            OracleVal::Bool(true) => OracleVal::Bool(true),
                            _ => OracleVal::Invalid,
                        },
                        _ => OracleVal::Invalid,
                    },
                    LogicOp::Implies => match lv {
                        OracleVal::Bool(false) => OracleVal::Bool(true),
                        OracleVal::Bool(true) => right.eval_oracle(env),
                        OracleVal::Null => match right.eval_oracle(env) {
                            OracleVal::Bool(true) => OracleVal::Bool(true),
                            OracleVal::Invalid => OracleVal::Invalid,
                            _ => OracleVal::Null,
                        },
                        OracleVal::Invalid => match right.eval_oracle(env) {
                            OracleVal::Bool(true) => OracleVal::Bool(true),
                            _ => OracleVal::Invalid,
                        },
                        _ => OracleVal::Invalid,
                    },
                }
            }
            Self::IntCmp { op, left, right } => {
                let lv = left.eval_oracle(env);
                let rv = right.eval_oracle(env);
                eval_cmp_oracle(*op, &lv, &rv)
            }
            Self::StrCmp { op, left, right } => {
                let lv = left.eval_oracle();
                let rv = right.eval_oracle();
                eval_cmp_oracle(*op, &lv, &rv)
            }
            Self::StrStartsWith { target, prefix } => {
                match (target.eval_oracle(), prefix.eval_oracle()) {
                    (OracleVal::Str(t), OracleVal::Str(p)) => OracleVal::Bool(t.starts_with(&p)),
                    _ => OracleVal::Invalid,
                }
            }
            Self::StrEndsWith { target, suffix } => {
                match (target.eval_oracle(), suffix.eval_oracle()) {
                    (OracleVal::Str(t), OracleVal::Str(s)) => OracleVal::Bool(t.ends_with(&s)),
                    _ => OracleVal::Invalid,
                }
            }
            Self::StrMatches { target, kind } => match target.eval_oracle() {
                OracleVal::Str(t) => OracleVal::Bool(kind.matches_oracle(&t)),
                _ => OracleVal::Invalid,
            },
            Self::SeqIsEmpty(seq) => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => OracleVal::Bool(items.is_empty()),
                _ => OracleVal::Invalid,
            },
            Self::SeqNotEmpty(seq) => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => OracleVal::Bool(!items.is_empty()),
                _ => OracleVal::Invalid,
            },
            Self::SeqIncludes { seq, elem } => {
                match (seq.eval_oracle(env), elem.eval_oracle(env)) {
                    (OracleVal::Seq(items), OracleVal::Int(target)) => {
                        OracleVal::Bool(items.contains(&Some(target)))
                    }
                    (OracleVal::Seq(items), OracleVal::Null) => {
                        OracleVal::Bool(items.contains(&None))
                    }
                    _ => OracleVal::Invalid,
                }
            }
            Self::SeqExists { seq, var, pred } => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut saw_invalid = false;
                    for item in items {
                        let bound = item.map_or(OracleVal::Null, OracleVal::Int);
                        let prev = env.insert(var.clone(), bound);
                        let res = pred.eval_oracle(env);
                        restore_var(env, var, prev);
                        match res {
                            OracleVal::Bool(true) => return OracleVal::Bool(true),
                            OracleVal::Bool(false) => {}
                            _ => saw_invalid = true,
                        }
                    }
                    if saw_invalid {
                        OracleVal::Invalid
                    } else {
                        OracleVal::Bool(false)
                    }
                }
                _ => OracleVal::Invalid,
            },
            Self::SeqForAll { seq, var, pred } => match seq.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut saw_invalid = false;
                    for item in items {
                        let bound = item.map_or(OracleVal::Null, OracleVal::Int);
                        let prev = env.insert(var.clone(), bound);
                        let res = pred.eval_oracle(env);
                        restore_var(env, var, prev);
                        match res {
                            OracleVal::Bool(false) => return OracleVal::Bool(false),
                            OracleVal::Bool(true) => {}
                            _ => saw_invalid = true,
                        }
                    }
                    if saw_invalid {
                        OracleVal::Invalid
                    } else {
                        OracleVal::Bool(true)
                    }
                }
                _ => OracleVal::Invalid,
            },
            Self::If {
                cond,
                then_br,
                else_br,
            } => match cond.eval_oracle(env) {
                OracleVal::Bool(true) => then_br.eval_oracle(env),
                OracleVal::Bool(false) => else_br.eval_oracle(env),
                _ => OracleVal::Invalid,
            },
            Self::LetInt { name, val, body } => {
                let bound = val.eval_oracle(env);
                let prev = env.insert(name.clone(), bound);
                let res = body.eval_oracle(env);
                restore_var(env, name, prev);
                res
            }
        }
    }
}

impl SeqExpr {
    fn to_ocl(&self) -> String {
        match self {
            Self::Lit(items) => {
                let inner: Vec<String> = items
                    .iter()
                    .map(|v| {
                        if *v < 0 {
                            format!("({v})")
                        } else {
                            v.to_string()
                        }
                    })
                    .collect();
                format!("Sequence{{{}}}", inner.join(", "))
            }
            Self::Range { start, end } => {
                let s = if *start < 0 {
                    format!("({start})")
                } else {
                    start.to_string()
                };
                let e = if *end < 0 {
                    format!("({end})")
                } else {
                    end.to_string()
                };
                format!("Sequence{{{s}..{e}}}")
            }
            Self::Select { src, var, pred } => {
                format!("({}->select({var} | {}))", src.to_ocl(), pred.to_ocl())
            }
            Self::Reject { src, var, pred } => {
                format!("({}->reject({var} | {}))", src.to_ocl(), pred.to_ocl())
            }
            Self::Collect { src, var, body } => {
                format!("({}->collect({var} | {}))", src.to_ocl(), body.to_ocl())
            }
        }
    }

    fn eval_oracle(&self, env: &mut BTreeMap<String, OracleVal>) -> OracleVal {
        match self {
            Self::Lit(items) => OracleVal::Seq(items.iter().copied().map(Some).collect()),
            Self::Range { start, end } => {
                let mut out = Vec::new();
                if start <= end {
                    for v in *start..=*end {
                        out.push(Some(v));
                    }
                } else {
                    for v in (*end..=*start).rev() {
                        out.push(Some(v));
                    }
                }
                OracleVal::Seq(out)
            }
            Self::Select { src, var, pred } => match src.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut out = Vec::new();
                    let mut saw_invalid = false;
                    for item in items {
                        let bound = item.map_or(OracleVal::Null, OracleVal::Int);
                        let prev = env.insert(var.clone(), bound);
                        let res = pred.eval_oracle(env);
                        restore_var(env, var, prev);
                        match res {
                            OracleVal::Bool(true) => out.push(item),
                            OracleVal::Bool(false) => {}
                            _ => saw_invalid = true,
                        }
                    }
                    if saw_invalid {
                        OracleVal::Invalid
                    } else {
                        OracleVal::Seq(out)
                    }
                }
                _ => OracleVal::Invalid,
            },
            Self::Reject { src, var, pred } => match src.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut out = Vec::new();
                    let mut saw_invalid = false;
                    for item in items {
                        let bound = item.map_or(OracleVal::Null, OracleVal::Int);
                        let prev = env.insert(var.clone(), bound);
                        let res = pred.eval_oracle(env);
                        restore_var(env, var, prev);
                        match res {
                            OracleVal::Bool(false) => out.push(item),
                            OracleVal::Bool(true) => {}
                            _ => saw_invalid = true,
                        }
                    }
                    if saw_invalid {
                        OracleVal::Invalid
                    } else {
                        OracleVal::Seq(out)
                    }
                }
                _ => OracleVal::Invalid,
            },
            Self::Collect { src, var, body } => match src.eval_oracle(env) {
                OracleVal::Seq(items) => {
                    let mut out = Vec::new();
                    for item in items {
                        let bound = item.map_or(OracleVal::Null, OracleVal::Int);
                        let prev = env.insert(var.clone(), bound);
                        let res = body.eval_oracle(env);
                        restore_var(env, var, prev);
                        match res {
                            OracleVal::Int(v) => out.push(Some(v)),
                            OracleVal::Null => out.push(None),
                            _ => return OracleVal::Invalid,
                        }
                    }
                    OracleVal::Seq(out)
                }
                _ => OracleVal::Invalid,
            },
        }
    }
}

impl GenExpr {
    fn to_ocl(&self) -> String {
        match self {
            Self::Int(e) => e.to_ocl(),
            Self::Bool(e) => e.to_ocl(),
            Self::Seq(e) => e.to_ocl(),
        }
    }

    fn eval_oracle(&self) -> OracleVal {
        let mut env = BTreeMap::new();
        match self {
            Self::Int(e) => e.eval_oracle(&mut env),
            Self::Bool(e) => e.eval_oracle(&mut env),
            Self::Seq(e) => e.eval_oracle(&mut env),
        }
    }
}

fn restore_var(env: &mut BTreeMap<String, OracleVal>, name: &str, prev: Option<OracleVal>) {
    if let Some(old) = prev {
        env.insert(name.to_string(), old);
    } else {
        env.remove(name);
    }
}

const fn cmp_symbol(op: CmpOp) -> &'static str {
    match op {
        CmpOp::Eq => "=",
        CmpOp::Ne => "<>",
        CmpOp::Lt => "<",
        CmpOp::Lte => "<=",
        CmpOp::Gt => ">",
        CmpOp::Gte => ">=",
    }
}

fn eval_cmp_oracle(op: CmpOp, lv: &OracleVal, rv: &OracleVal) -> OracleVal {
    if matches!(lv, OracleVal::Invalid) || matches!(rv, OracleVal::Invalid) {
        return OracleVal::Invalid;
    }
    match op {
        CmpOp::Eq => match (lv, rv) {
            (OracleVal::Null, OracleVal::Null) => OracleVal::Bool(true),
            (OracleVal::Null, _) | (_, OracleVal::Null) => OracleVal::Bool(false),
            (OracleVal::Int(a), OracleVal::Int(b)) => OracleVal::Bool(a == b),
            (OracleVal::Str(a), OracleVal::Str(b)) => OracleVal::Bool(a == b),
            (OracleVal::Bool(a), OracleVal::Bool(b)) => OracleVal::Bool(a == b),
            _ => OracleVal::Bool(false),
        },
        CmpOp::Ne => match eval_cmp_oracle(CmpOp::Eq, lv, rv) {
            OracleVal::Bool(b) => OracleVal::Bool(!b),
            other => other,
        },
        CmpOp::Lt | CmpOp::Lte | CmpOp::Gt | CmpOp::Gte => match (lv, rv) {
            (OracleVal::Int(a), OracleVal::Int(b)) => OracleVal::Bool(match op {
                CmpOp::Lt => a < b,
                CmpOp::Lte => a <= b,
                CmpOp::Gt => a > b,
                CmpOp::Gte => a >= b,
                _ => unreachable!(),
            }),
            (OracleVal::Str(a), OracleVal::Str(b)) => OracleVal::Bool(match op {
                CmpOp::Lt => a < b,
                CmpOp::Lte => a <= b,
                CmpOp::Gt => a > b,
                CmpOp::Gte => a >= b,
                _ => unreachable!(),
            }),
            _ => OracleVal::Invalid,
        },
    }
}

// ---------------------------------------------------------------------------
// Seeded Random Expression Generator
// ---------------------------------------------------------------------------

const STR_CORPUS: &[&str] = &[
    "",
    "alpha",
    "beta",
    "gamma",
    "ord-123",
    "ord-0",
    "ord-abc",
    "alpha_42",
    "beta_007",
    "gamma_",
    "ABC-12",
    "XYZ-99",
    "AB-12",
    "abc-12",
    "hello_world",
    "prefix_item_suffix",
    "vip_customer",
    "std_customer",
];

const AFFIX_CORPUS: &[&str] = &[
    "",
    "a",
    "ord-",
    "alpha",
    "beta",
    "ABC",
    "suffix",
    "12",
    "_customer",
    "z",
];

#[derive(Default, Debug)]
struct CategoryStats {
    arith: usize,
    cmp: usize,
    logic3v: usize,
    if_else: usize,
    let_in: usize,
    collections: usize,
    strings: usize,
}

fn gen_str_expr(rng: &mut SplitMix64, allow_undef: bool) -> StrExpr {
    if allow_undef {
        match rng.next_usize(16) {
            0 => return StrExpr::Null,
            1 => return StrExpr::Invalid,
            _ => {}
        }
    }
    let s = STR_CORPUS[rng.next_usize(STR_CORPUS.len())];
    StrExpr::Lit(s.to_string())
}

fn gen_affix_expr(rng: &mut SplitMix64, allow_undef: bool) -> StrExpr {
    if allow_undef {
        match rng.next_usize(16) {
            0 => return StrExpr::Null,
            1 => return StrExpr::Invalid,
            _ => {}
        }
    }
    let s = AFFIX_CORPUS[rng.next_usize(AFFIX_CORPUS.len())];
    StrExpr::Lit(s.to_string())
}

fn gen_int_expr(rng: &mut SplitMix64, depth: usize, vars: &[String]) -> IntExpr {
    if depth == 0 {
        if !vars.is_empty() && rng.next_usize(3) == 0 {
            let v = &vars[rng.next_usize(vars.len())];
            return IntExpr::Var(v.clone());
        }
        return match rng.next_usize(18) {
            0 => IntExpr::Null,
            1 => IntExpr::Invalid,
            _ => IntExpr::Lit(rng.next_i64_range(-25, 25)),
        };
    }

    match rng.next_usize(7) {
        0 => {
            if !vars.is_empty() && rng.next_bool() {
                IntExpr::Var(vars[rng.next_usize(vars.len())].clone())
            } else {
                IntExpr::Lit(rng.next_i64_range(-50, 50))
            }
        }
        1 => IntExpr::Neg(Box::new(gen_int_expr(rng, depth - 1, vars))),
        2 | 3 => {
            let op = match rng.next_usize(7) {
                0 => ArithOp::Add,
                1 => ArithOp::Sub,
                2 => ArithOp::Mul,
                3 => ArithOp::InfixDiv,
                4 => ArithOp::MethodDiv,
                5 => ArithOp::InfixMod,
                _ => ArithOp::MethodMod,
            };
            let left = gen_int_expr(rng, depth - 1, vars);
            let right = if matches!(
                op,
                ArithOp::InfixDiv | ArithOp::MethodDiv | ArithOp::InfixMod | ArithOp::MethodMod
            ) && rng.next_usize(6) == 0
            {
                // Intentionally inject division/mod by zero -> Invalid.
                IntExpr::Lit(0)
            } else {
                gen_int_expr(rng, depth - 1, vars)
            };
            IntExpr::Bin {
                op,
                left: Box::new(left),
                right: Box::new(right),
            }
        }
        4 => IntExpr::If {
            cond: Box::new(gen_bool_expr(rng, depth - 1, vars)),
            then_br: Box::new(gen_int_expr(rng, depth - 1, vars)),
            else_br: Box::new(gen_int_expr(rng, depth - 1, vars)),
        },
        5 => {
            let name = format!("v{depth}");
            let val = gen_int_expr(rng, depth - 1, vars);
            let mut next_vars = vars.to_vec();
            if !next_vars.contains(&name) {
                next_vars.push(name.clone());
            }
            let body = gen_int_expr(rng, depth - 1, &next_vars);
            IntExpr::Let {
                name,
                val: Box::new(val),
                body: Box::new(body),
            }
        }
        _ => {
            let seq = gen_seq_expr(rng, depth - 1, vars);
            if rng.next_bool() {
                IntExpr::SeqSize(Box::new(seq))
            } else {
                IntExpr::SeqSum(Box::new(seq))
            }
        }
    }
}

fn gen_cmp_op(rng: &mut SplitMix64) -> CmpOp {
    match rng.next_usize(6) {
        0 => CmpOp::Eq,
        1 => CmpOp::Ne,
        2 => CmpOp::Lt,
        3 => CmpOp::Lte,
        4 => CmpOp::Gt,
        _ => CmpOp::Gte,
    }
}

fn gen_bool_expr(rng: &mut SplitMix64, depth: usize, vars: &[String]) -> BoolExpr {
    if depth == 0 {
        return match rng.next_usize(8) {
            0 => BoolExpr::Lit(true),
            1 => BoolExpr::Lit(false),
            2 => BoolExpr::Null,
            3 => BoolExpr::Invalid,
            4 => BoolExpr::IntCmp {
                op: gen_cmp_op(rng),
                left: Box::new(gen_int_expr(rng, 0, vars)),
                right: Box::new(gen_int_expr(rng, 0, vars)),
            },
            5 => BoolExpr::StrStartsWith {
                target: Box::new(gen_str_expr(rng, true)),
                prefix: Box::new(gen_affix_expr(rng, true)),
            },
            6 => BoolExpr::StrEndsWith {
                target: Box::new(gen_str_expr(rng, true)),
                suffix: Box::new(gen_affix_expr(rng, true)),
            },
            _ => {
                let kind = match rng.next_usize(4) {
                    0 => StrRegexKind::AlphaLower,
                    1 => StrRegexKind::PrefixNum,
                    2 => StrRegexKind::Alternation,
                    _ => StrRegexKind::UpperCode,
                };
                BoolExpr::StrMatches {
                    target: Box::new(gen_str_expr(rng, true)),
                    kind,
                }
            }
        };
    }

    match rng.next_usize(10) {
        0 => BoolExpr::Not(Box::new(gen_bool_expr(rng, depth - 1, vars))),
        1 | 2 => {
            let op = match rng.next_usize(3) {
                0 => LogicOp::And,
                1 => LogicOp::Or,
                _ => LogicOp::Implies,
            };
            BoolExpr::Logic {
                op,
                left: Box::new(gen_bool_expr(rng, depth - 1, vars)),
                right: Box::new(gen_bool_expr(rng, depth - 1, vars)),
            }
        }
        3 => BoolExpr::IntCmp {
            op: gen_cmp_op(rng),
            left: Box::new(gen_int_expr(rng, depth - 1, vars)),
            right: Box::new(gen_int_expr(rng, depth - 1, vars)),
        },
        4 => BoolExpr::StrCmp {
            op: gen_cmp_op(rng),
            left: Box::new(gen_str_expr(rng, true)),
            right: Box::new(gen_str_expr(rng, true)),
        },
        5 => match rng.next_usize(3) {
            0 => BoolExpr::StrStartsWith {
                target: Box::new(gen_str_expr(rng, true)),
                prefix: Box::new(gen_affix_expr(rng, true)),
            },
            1 => BoolExpr::StrEndsWith {
                target: Box::new(gen_str_expr(rng, true)),
                suffix: Box::new(gen_affix_expr(rng, true)),
            },
            _ => {
                let kind = match rng.next_usize(4) {
                    0 => StrRegexKind::AlphaLower,
                    1 => StrRegexKind::PrefixNum,
                    2 => StrRegexKind::Alternation,
                    _ => StrRegexKind::UpperCode,
                };
                BoolExpr::StrMatches {
                    target: Box::new(gen_str_expr(rng, true)),
                    kind,
                }
            }
        },
        6 => {
            let seq = gen_seq_expr(rng, depth - 1, vars);
            match rng.next_usize(3) {
                0 => BoolExpr::SeqIsEmpty(Box::new(seq)),
                1 => BoolExpr::SeqNotEmpty(Box::new(seq)),
                _ => BoolExpr::SeqIncludes {
                    seq: Box::new(seq),
                    elem: Box::new(gen_int_expr(rng, 0, vars)),
                },
            }
        }
        7 => {
            let seq = gen_seq_expr(rng, depth - 1, vars);
            let var = format!("e{depth}");
            let mut next_vars = vars.to_vec();
            if !next_vars.contains(&var) {
                next_vars.push(var.clone());
            }
            let pred = gen_bool_expr(rng, 0, &next_vars);
            if rng.next_bool() {
                BoolExpr::SeqExists {
                    seq: Box::new(seq),
                    var,
                    pred: Box::new(pred),
                }
            } else {
                BoolExpr::SeqForAll {
                    seq: Box::new(seq),
                    var,
                    pred: Box::new(pred),
                }
            }
        }
        8 => BoolExpr::If {
            cond: Box::new(gen_bool_expr(rng, depth - 1, vars)),
            then_br: Box::new(gen_bool_expr(rng, depth - 1, vars)),
            else_br: Box::new(gen_bool_expr(rng, depth - 1, vars)),
        },
        _ => {
            let name = format!("b{depth}");
            let val = gen_int_expr(rng, depth - 1, vars);
            let mut next_vars = vars.to_vec();
            if !next_vars.contains(&name) {
                next_vars.push(name.clone());
            }
            let body = gen_bool_expr(rng, depth - 1, &next_vars);
            BoolExpr::LetInt {
                name,
                val: Box::new(val),
                body: Box::new(body),
            }
        }
    }
}

fn gen_seq_expr(rng: &mut SplitMix64, depth: usize, vars: &[String]) -> SeqExpr {
    if depth == 0 || rng.next_usize(3) == 0 {
        if rng.next_usize(4) == 0 {
            let start = rng.next_i64_range(-5, 8);
            let len = rng.next_i64_range(0, 10);
            let end = if rng.next_bool() {
                start + len
            } else {
                start - len
            };
            return SeqExpr::Range { start, end };
        }
        let len = rng.next_usize(10);
        let mut items = Vec::with_capacity(len);
        for _ in 0..len {
            items.push(rng.next_i64_range(-12, 12));
        }
        return SeqExpr::Lit(items);
    }

    let src = gen_seq_expr(rng, depth - 1, vars);
    let var = format!("x{depth}");
    let mut next_vars = vars.to_vec();
    if !next_vars.contains(&var) {
        next_vars.push(var.clone());
    }
    match rng.next_usize(3) {
        0 => SeqExpr::Select {
            src: Box::new(src),
            var,
            pred: Box::new(gen_bool_expr(rng, 0, &next_vars)),
        },
        1 => SeqExpr::Reject {
            src: Box::new(src),
            var,
            pred: Box::new(gen_bool_expr(rng, 0, &next_vars)),
        },
        _ => SeqExpr::Collect {
            src: Box::new(src),
            var,
            body: Box::new(gen_int_expr(rng, 0, &next_vars)),
        },
    }
}

/// Generate a balanced top-level expression covering all required OCL categories.
fn gen_top_expr(rng: &mut SplitMix64, idx: usize, stats: &mut CategoryStats) -> GenExpr {
    let vars: Vec<String> = Vec::new();
    match idx % 7 {
        0 => {
            stats.arith += 1;
            GenExpr::Int(gen_int_expr(rng, 2, &vars))
        }
        1 => {
            stats.cmp += 1;
            let op = gen_cmp_op(rng);
            if rng.next_bool() {
                GenExpr::Bool(BoolExpr::IntCmp {
                    op,
                    left: Box::new(gen_int_expr(rng, 1, &vars)),
                    right: Box::new(gen_int_expr(rng, 1, &vars)),
                })
            } else {
                GenExpr::Bool(BoolExpr::StrCmp {
                    op,
                    left: Box::new(gen_str_expr(rng, true)),
                    right: Box::new(gen_str_expr(rng, true)),
                })
            }
        }
        2 => {
            stats.logic3v += 1;
            let op = match rng.next_usize(3) {
                0 => LogicOp::And,
                1 => LogicOp::Or,
                _ => LogicOp::Implies,
            };
            let expr = BoolExpr::Logic {
                op,
                left: Box::new(gen_bool_expr(rng, 1, &vars)),
                right: Box::new(gen_bool_expr(rng, 1, &vars)),
            };
            if rng.next_bool() {
                GenExpr::Bool(BoolExpr::Not(Box::new(expr)))
            } else {
                GenExpr::Bool(expr)
            }
        }
        3 => {
            stats.if_else += 1;
            if rng.next_bool() {
                GenExpr::Int(IntExpr::If {
                    cond: Box::new(gen_bool_expr(rng, 1, &vars)),
                    then_br: Box::new(gen_int_expr(rng, 1, &vars)),
                    else_br: Box::new(gen_int_expr(rng, 1, &vars)),
                })
            } else {
                GenExpr::Bool(BoolExpr::If {
                    cond: Box::new(gen_bool_expr(rng, 1, &vars)),
                    then_br: Box::new(gen_bool_expr(rng, 1, &vars)),
                    else_br: Box::new(gen_bool_expr(rng, 1, &vars)),
                })
            }
        }
        4 => {
            stats.let_in += 1;
            let v1 = gen_int_expr(rng, 1, &vars);
            let scope1 = vec!["a".to_string()];
            let v2 = gen_int_expr(rng, 1, &scope1);
            let scope2 = vec!["a".to_string(), "b".to_string()];
            let body = gen_int_expr(rng, 1, &scope2);
            GenExpr::Int(IntExpr::Let {
                name: "a".to_string(),
                val: Box::new(v1),
                body: Box::new(IntExpr::Let {
                    name: "b".to_string(),
                    val: Box::new(v2),
                    body: Box::new(body),
                }),
            })
        }
        5 => {
            stats.collections += 1;
            let seq = gen_seq_expr(rng, 2, &vars);
            match rng.next_usize(7) {
                0 => GenExpr::Seq(seq),
                1 => GenExpr::Int(IntExpr::SeqSize(Box::new(seq))),
                2 => GenExpr::Int(IntExpr::SeqSum(Box::new(seq))),
                3 => GenExpr::Bool(BoolExpr::SeqIsEmpty(Box::new(seq))),
                4 => GenExpr::Bool(BoolExpr::SeqNotEmpty(Box::new(seq))),
                5 => GenExpr::Bool(BoolExpr::SeqIncludes {
                    seq: Box::new(seq),
                    elem: Box::new(gen_int_expr(rng, 0, &vars)),
                }),
                _ => {
                    let v = "it".to_string();
                    let next_vars = vec![v.clone()];
                    let pred = gen_bool_expr(rng, 0, &next_vars);
                    if rng.next_bool() {
                        GenExpr::Bool(BoolExpr::SeqExists {
                            seq: Box::new(seq),
                            var: v,
                            pred: Box::new(pred),
                        })
                    } else {
                        GenExpr::Bool(BoolExpr::SeqForAll {
                            seq: Box::new(seq),
                            var: v,
                            pred: Box::new(pred),
                        })
                    }
                }
            }
        }
        _ => {
            stats.strings += 1;
            match rng.next_usize(3) {
                0 => GenExpr::Bool(BoolExpr::StrStartsWith {
                    target: Box::new(gen_str_expr(rng, true)),
                    prefix: Box::new(gen_affix_expr(rng, true)),
                }),
                1 => GenExpr::Bool(BoolExpr::StrEndsWith {
                    target: Box::new(gen_str_expr(rng, true)),
                    suffix: Box::new(gen_affix_expr(rng, true)),
                }),
                _ => {
                    let kind = match rng.next_usize(4) {
                        0 => StrRegexKind::AlphaLower,
                        1 => StrRegexKind::PrefixNum,
                        2 => StrRegexKind::Alternation,
                        _ => StrRegexKind::UpperCode,
                    };
                    GenExpr::Bool(BoolExpr::StrMatches {
                        target: Box::new(gen_str_expr(rng, true)),
                        kind,
                    })
                }
            }
        }
    }
}

fn run_seed_pass(seed: u64, count: usize) -> (u64, CategoryStats) {
    let ocl = Ocl::new(StressMetamodel);
    let ctx = EmptyContext;
    let mut rng = SplitMix64::new(seed);
    let mut trace_hash = Fnv64::new();
    let mut stats = CategoryStats::default();

    for idx in 0..count {
        let gen = gen_top_expr(&mut rng, idx, &mut stats);
        let expr_str = gen.to_ocl();
        let expected = gen.eval_oracle();

        let ast = ocl.parse_expression(&expr_str).unwrap_or_else(|err| {
            panic!("seed=0x{seed:04x} idx={idx}: parse failed for `{expr_str}`: {err}")
        });
        let query = ocl.create_query(&ast);

        let actual_1 = query.evaluate(&ctx).unwrap_or_else(|err| {
            panic!("seed=0x{seed:04x} idx={idx}: eval#1 failed for `{expr_str}`: {err}")
        });
        let actual_2 = query.evaluate(&ctx).unwrap_or_else(|err| {
            panic!("seed=0x{seed:04x} idx={idx}: eval#2 failed for `{expr_str}`: {err}")
        });

        // Verify Query<M> stability across repeated evaluate calls.
        assert_eq!(
            actual_1, actual_2,
            "seed=0x{seed:04x} idx={idx}: Query<M>::evaluate non-repeatable for `{expr_str}`"
        );
        assert_eq!(
            single_value_fnv64(&actual_1),
            single_value_fnv64(&actual_2),
            "seed=0x{seed:04x} idx={idx}: canonical FNV-64 drifted across repeat evaluate"
        );

        // Verify 100% agreement with independent Rust semantic oracle.
        assert!(
            expected.matches_ocl(&actual_1),
            "seed=0x{seed:04x} idx={idx}: semantic oracle mismatch for `{expr_str}`:\n  expected={expected:?}\n  actual={actual_1:?}"
        );

        trace_hash.write_u64(idx as u64);
        hash_ocl_value_canonical(&actual_1, &mut trace_hash);
    }

    (trace_hash.finish(), stats)
}

#[test]
fn dst_w39_ocl_library_stress() {
    assert!(
        tree_sitter_ocl::has_parser(),
        "tree-sitter-ocl parser must be available"
    );

    let start = Instant::now();
    let mut total_exprs: usize = 0;

    for &seed in &SEEDS {
        let (hash_pass1, stats1) = run_seed_pass(seed, EXPRS_PER_SEED);
        let (hash_pass2, _stats2) = run_seed_pass(seed, EXPRS_PER_SEED);

        assert_eq!(
            hash_pass1, hash_pass2,
            "seed=0x{seed:04x}: FNV-64 trace mismatch between independent passes"
        );
        assert!(stats1.arith > 0);
        assert!(stats1.cmp > 0);
        assert!(stats1.logic3v > 0);
        assert!(stats1.if_else > 0);
        assert!(stats1.let_in > 0);
        assert!(stats1.collections > 0);
        assert!(stats1.strings > 0);

        total_exprs += EXPRS_PER_SEED;
        println!(
            "[W39-0 DST] seed=0x{seed:04x} exprs={EXPRS_PER_SEED} fnv64=0x{hash_pass1:016x} parity=PASS (arith={} cmp={} logic3v={} if={} let={} col={} str={})",
            stats1.arith,
            stats1.cmp,
            stats1.logic3v,
            stats1.if_else,
            stats1.let_in,
            stats1.collections,
            stats1.strings,
        );
    }

    let elapsed = start.elapsed();
    println!(
        "[W39-0 DST] TOTAL unique_exprs={total_exprs} (x2 parity passes, x2 repeat evals = {} evaluations) elapsed={:.3}s",
        total_exprs * 4,
        elapsed.as_secs_f64()
    );
}

// ---------------------------------------------------------------------------
// Domain Object Stress & Canonical Object Identity Determinism (8 seeds)
// ---------------------------------------------------------------------------

fn build_domain_rows(seed: u64, count: usize) -> Vec<OrderRow> {
    const STATUSES: &[&str] = &["active", "pending", "cancelled", "closed"];
    const REGIONS: &[Option<&str>] = &[Some("eu"), Some("us"), Some("apac"), None];

    let mut rng = SplitMix64::new(seed ^ 0xA5A5_5A5A_1234_5678);
    let mut rows = Vec::with_capacity(count);
    for i in 0..count {
        let line_count = rng.next_usize(6);
        let mut lines = Vec::with_capacity(line_count);
        for j in 0..line_count {
            let sku_prefix = if rng.next_bool() { "SKU-" } else { "PRM-" };
            lines.push(Arc::new(OrderLine {
                id: format!("L-{i}-{j}"),
                amount: rng.next_i64_range(10, 500),
                qty: rng.next_i64_range(1, 10),
                taxable: rng.next_bool(),
                sku: format!("{sku_prefix}{:03}", rng.next_usize(1000)),
            }));
        }
        let code_prefix = if i % 3 == 0 { "ORD-" } else { "INV-" };
        rows.push(OrderRow {
            id: format!("O-{i:05}"),
            status: STATUSES[rng.next_usize(STATUSES.len())].to_string(),
            code: format!("{code_prefix}{:04}", (i * 7 + rng.next_usize(100)) % 10_000),
            price: rng.next_i64_range(10, 2000),
            qty: rng.next_i64_range(1, 20),
            discount: rng.next_i64_range(0, 150),
            is_vip: rng.next_bool(),
            region: REGIONS[rng.next_usize(REGIONS.len())].map(str::to_string),
            lines,
        });
    }
    rows
}

fn run_domain_seed_pass(seed: u64) -> u64 {
    let ocl = Ocl::new(StressMetamodel);
    let rows = build_domain_rows(seed, 100);

    let q_pred = ocl
        .create_query_from_str(
            "self.status = 'active' and self.price * self.qty > 1000 and self.code.startsWith('ORD-')",
        )
        .unwrap();
    let q_branch = ocl
        .create_query_from_str(
            "if self.is_vip then self.price * self.qty - self.discount else self.price * self.qty endif",
        )
        .unwrap();
    let q_rel_sum = ocl
        .create_query_from_str("self.lines->collect(l | l.amount * l.qty)->sum()")
        .unwrap();
    let q_rel_select = ocl
        .create_query_from_str("self.lines->select(l | l.taxable and l.amount >= 200)")
        .unwrap();
    let q_rel_quant = ocl
        .create_query_from_str(
            "self.lines->notEmpty() implies self.lines->exists(l | l.sku.startsWith('PRM-'))",
        )
        .unwrap();
    let q_null_safe = ocl
        .create_query_from_str("self.region.oclIsUndefined() or self.region = 'eu'")
        .unwrap();

    let mut h = Fnv64::new();

    for row in &rows {
        // 1. Predicate query
        let v_pred = q_pred.evaluate(row).unwrap();
        let exp_pred =
            row.status == "active" && row.price * row.qty > 1000 && row.code.starts_with("ORD-");
        assert_eq!(v_pred, OclValue::Boolean(exp_pred));
        hash_ocl_value_canonical(&v_pred, &mut h);

        // 2. Conditional computed field query
        let v_branch = q_branch.evaluate(row).unwrap();
        let exp_branch = if row.is_vip {
            row.price * row.qty - row.discount
        } else {
            row.price * row.qty
        };
        assert_eq!(v_branch, OclValue::Integer(exp_branch));
        hash_ocl_value_canonical(&v_branch, &mut h);

        // 3. Relation aggregate sum
        let v_sum = q_rel_sum.evaluate(row).unwrap();
        let exp_sum: i64 = row.lines.iter().map(|l| l.amount * l.qty).sum();
        assert_eq!(v_sum, OclValue::Integer(exp_sum));
        hash_ocl_value_canonical(&v_sum, &mut h);

        // 4. Relation select returning Sequence<OclValue::Object> (tests non-pointer FNV-64!)
        let v_sel = q_rel_select.evaluate(row).unwrap();
        let exp_ids: Vec<&str> = row
            .lines
            .iter()
            .filter(|l| l.taxable && l.amount >= 200)
            .map(|l| l.id.as_str())
            .collect();
        match &v_sel {
            OclValue::Sequence(items) => {
                let got_ids: Vec<String> = items
                    .iter()
                    .map(|it| match it {
                        OclValue::Object(obj) => match obj.get_property("id") {
                            Some(OclValue::String(s)) => s,
                            other => panic!("unexpected id: {other:?}"),
                        },
                        other => panic!("expected Object, got {other:?}"),
                    })
                    .collect();
                assert_eq!(got_ids, exp_ids);
            }
            other => panic!("expected Sequence, got {other:?}"),
        }
        hash_ocl_value_canonical(&v_sel, &mut h);

        // 5. Quantifier + implies
        let v_quant = q_rel_quant.evaluate(row).unwrap();
        let exp_quant = row.lines.is_empty() || row.lines.iter().any(|l| l.sku.starts_with("PRM-"));
        assert_eq!(v_quant, OclValue::Boolean(exp_quant));
        hash_ocl_value_canonical(&v_quant, &mut h);

        // 6. Null-safe property check
        let v_null = q_null_safe.evaluate(row).unwrap();
        let exp_null = row.region.is_none() || row.region.as_deref() == Some("eu");
        assert_eq!(v_null, OclValue::Boolean(exp_null));
        hash_ocl_value_canonical(&v_null, &mut h);
    }

    h.finish()
}

#[test]
fn dst_w39_ocl_domain_object_stress() {
    for &seed in &SEEDS {
        // Two completely separate heap allocations of OrderRow/OrderLine -> distinct Arc pointers.
        let h1 = run_domain_seed_pass(seed);
        let h2 = run_domain_seed_pass(seed);
        assert_eq!(
            h1, h2,
            "seed=0x{seed:04x}: domain object canonical FNV-64 diverged (pointer leak?)"
        );
        println!(
            "[W39-0 DOMAIN DST] seed=0x{seed:04x} rows=100 queries=6 fnv64=0x{h1:016x} parity=PASS"
        );
    }
}

// ---------------------------------------------------------------------------
// Reproducible Baseline `--release` Benchmark Harness (set OCL_RUN_BENCH=1)
// ---------------------------------------------------------------------------

fn load_corpus_expressions() -> Vec<String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let path = manifest_dir.join("../../benchmarks/expressions.txt");
    let contents = fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
    contents
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(String::from)
        .collect()
}

fn percentile_ns(sorted_ns: &[u64], pct: f64) -> f64 {
    if sorted_ns.is_empty() {
        return 0.0;
    }
    let idx = ((sorted_ns.len() - 1) as f64 * pct).round() as usize;
    sorted_ns[idx.min(sorted_ns.len() - 1)] as f64
}

#[test]
fn bench_w39_ocl_baseline_report() {
    let corpus = load_corpus_expressions();
    assert!(
        corpus.len() >= 90,
        "expected >= 90 expressions in benchmarks/expressions.txt, got {}",
        corpus.len()
    );

    let domain_exprs: [(&str, &str); 8] = [
        ("dom_eq_filter", "self.status = 'active'"),
        (
            "dom_hybrid_pred",
            "self.status = 'active' and self.price * self.qty > 1000",
        ),
        (
            "dom_if_computed",
            "if self.is_vip then self.price * self.qty - self.discount else self.price * self.qty endif",
        ),
        (
            "dom_str_prefix",
            "self.code.startsWith('ORD-') and self.status <> 'cancelled'",
        ),
        (
            "dom_str_regex",
            "self.code.matches('(ORD|INV)-[0-9]{4}')",
        ),
        (
            "dom_rel_sum",
            "self.lines->collect(l | l.amount * l.qty)->sum()",
        ),
        (
            "dom_rel_select_size",
            "self.lines->select(l | l.taxable and l.amount >= 200)->size()",
        ),
        (
            "dom_rel_exists",
            "self.lines->exists(l | l.sku.startsWith('PRM-'))",
        ),
    ];

    let ocl = Ocl::new(StressMetamodel);
    let helper = ocl.create_helper();
    let empty_ctx = EmptyContext;

    // Always verify corpus + domain expressions parse and evaluate cleanly (smoke check).
    let mut parsed_corpus = Vec::with_capacity(corpus.len());
    for (i, expr) in corpus.iter().enumerate() {
        let ast = helper
            .create_query(expr)
            .unwrap_or_else(|err| panic!("corpus[{i}] failed to parse `{expr}`: {err}"));
        let q = ocl.create_query(&ast);
        let _ = black_box(q.evaluate(&empty_ctx).unwrap());
        parsed_corpus.push(q);
    }

    let sample_rows = build_domain_rows(0x3901, 4);
    for (name, expr) in &domain_exprs {
        let q = ocl
            .create_query_from_str(expr)
            .unwrap_or_else(|err| panic!("domain expr `{name}` failed to parse: {err}"));
        let _ = black_box(q.evaluate(&sample_rows[0]).unwrap());
    }

    if std::env::var("OCL_RUN_BENCH").ok().as_deref() != Some("1") {
        println!(
            "[W39-0 BENCH SMOKE] corpus={} domain={} OK (set OCL_RUN_BENCH=1 for full release timings)",
            corpus.len(),
            domain_exprs.len()
        );
        return;
    }

    println!("=== W39-0 BASELINE RELEASE BENCHMARK REPORT ===");
    println!("corpus_expressions={}", corpus.len());

    // 1. Parse latency (corpus: benchmarks/expressions.txt)
    let parse_rounds: usize = 100;
    for expr in &corpus {
        let _ = black_box(ocl.parse_expression(expr).unwrap());
    }
    let mut corpus_parse_ns: Vec<u64> = Vec::with_capacity(corpus.len() * parse_rounds);
    let t_parse_all = Instant::now();
    for _ in 0..parse_rounds {
        for expr in &corpus {
            let t0 = Instant::now();
            let ast = ocl.parse_expression(expr).unwrap();
            let dt = t0.elapsed().as_nanos() as u64;
            black_box(ast);
            corpus_parse_ns.push(dt);
        }
    }
    let parse_all_secs = t_parse_all.elapsed().as_secs_f64();
    corpus_parse_ns.sort_unstable();
    let parse_mean_us =
        (corpus_parse_ns.iter().sum::<u64>() as f64) / (corpus_parse_ns.len() as f64) / 1_000.0;
    println!(
        "[PARSE CORPUS] samples={} min={:.2}us p50={:.2}us p95={:.2}us p99={:.2}us max={:.2}us mean={:.2}us throughput={:.0} parses/sec",
        corpus_parse_ns.len(),
        corpus_parse_ns[0] as f64 / 1_000.0,
        percentile_ns(&corpus_parse_ns, 0.50) / 1_000.0,
        percentile_ns(&corpus_parse_ns, 0.95) / 1_000.0,
        percentile_ns(&corpus_parse_ns, 0.99) / 1_000.0,
        *corpus_parse_ns.last().unwrap() as f64 / 1_000.0,
        parse_mean_us,
        (corpus_parse_ns.len() as f64) / parse_all_secs,
    );

    // 2. Parse latency (domain expressions, per-expression p50/p95/p99)
    let dom_parse_rounds: usize = 500;
    for (name, expr) in &domain_exprs {
        for _ in 0..20 {
            let _ = black_box(ocl.parse_expression(expr).unwrap());
        }
        let mut samples = Vec::with_capacity(dom_parse_rounds);
        for _ in 0..dom_parse_rounds {
            let t0 = Instant::now();
            let ast = ocl.parse_expression(expr).unwrap();
            let dt = t0.elapsed().as_nanos() as u64;
            black_box(ast);
            samples.push(dt);
        }
        samples.sort_unstable();
        println!(
            "[PARSE DOMAIN] name={name:<20} p50={:6.2}us p95={:6.2}us p99={:6.2}us",
            percentile_ns(&samples, 0.50) / 1_000.0,
            percentile_ns(&samples, 0.95) / 1_000.0,
            percentile_ns(&samples, 0.99) / 1_000.0,
        );
    }

    // 3. Evaluate throughput (parse-once / evaluate-many over 1, 100, 10_000 rows)
    let rows_10k = build_domain_rows(0x3901, 10_000);
    let row_counts: [usize; 3] = [1, 100, 10_000];

    for (name, expr) in &domain_exprs {
        let query = ocl.create_query_from_str(expr).unwrap();
        for &n_rows in &row_counts {
            let slice = &rows_10k[..n_rows];
            // Warmup
            for r in slice.iter().take(10) {
                let _ = black_box(query.evaluate(r).unwrap());
            }
            let reps: usize = match n_rows {
                1 => 20_000,
                100 => 200,
                _ => 5,
            };
            let t0 = Instant::now();
            let mut acc_count: usize = 0;
            for _ in 0..reps {
                for r in slice {
                    let v = query.evaluate(r).unwrap();
                    black_box(v);
                    acc_count += 1;
                }
            }
            let dt = t0.elapsed();
            let ns_per_row = dt.as_nanos() as f64 / acc_count as f64;
            let ops_per_sec = acc_count as f64 / dt.as_secs_f64();
            let batch_us = (dt.as_nanos() as f64 / reps as f64) / 1_000.0;
            println!(
                "[EVAL DOMAIN] name={name:<20} rows={n_rows:<5} batch={batch_us:9.2}us ns_per_row={ns_per_row:9.1} ops_per_sec={ops_per_sec:11.0}"
            );
        }
    }

    // 4. Corpus evaluate throughput (parse-once over 95 expressions)
    let corpus_eval_rounds: usize = 500;
    let t0 = Instant::now();
    let mut corpus_evals: usize = 0;
    for _ in 0..corpus_eval_rounds {
        for q in &parsed_corpus {
            let v = q.evaluate(&empty_ctx).unwrap();
            black_box(v);
            corpus_evals += 1;
        }
    }
    let dt_ce = t0.elapsed();
    let ns_per_expr = dt_ce.as_nanos() as f64 / corpus_evals as f64;
    println!(
        "[EVAL CORPUS] exprs={} rounds={} total_evals={} ns_per_expr={:.1} ops_per_sec={:.0}",
        parsed_corpus.len(),
        corpus_eval_rounds,
        corpus_evals,
        ns_per_expr,
        corpus_evals as f64 / dt_ce.as_secs_f64()
    );

    // 5. Parse-every-time vs Parse-once (Query<M> caching speedup on 1,000 rows)
    let cache_expr =
        "if self.is_vip then self.price * self.qty - self.discount else self.price * self.qty endif";
    let slice_1k = &rows_10k[..1_000];
    let t_no_cache = Instant::now();
    for r in slice_1k {
        let v = ocl.evaluate(cache_expr, r).unwrap();
        black_box(v);
    }
    let dt_no_cache = t_no_cache.elapsed();

    let t_cached = Instant::now();
    let cached_q = ocl.create_query_from_str(cache_expr).unwrap();
    for r in slice_1k {
        let v = cached_q.evaluate(r).unwrap();
        black_box(v);
    }
    let dt_cached = t_cached.elapsed();

    let speedup = dt_no_cache.as_secs_f64() / dt_cached.as_secs_f64();
    println!(
        "[CACHE SPEEDUP 1000 rows] parse_every_time={:.2}ms parse_once_cached={:.2}ms speedup={:.1}x",
        dt_no_cache.as_secs_f64() * 1_000.0,
        dt_cached.as_secs_f64() * 1_000.0,
        speedup
    );
}
