use std::cmp::Ordering;
use std::collections::HashMap;

use regex::Regex;

use crate::ast::*;
use crate::environment::{Environment, EvalContext};
use crate::error::EvalError;
use crate::metamodel::Metamodel;
use crate::types::{OclType, OclValue};

pub struct Evaluator<'a, M: Metamodel> {
    env: &'a Environment<M>,
}

impl<'a, M: Metamodel> Evaluator<'a, M> {
    pub fn new(env: &'a Environment<M>) -> Self {
        Self { env }
    }

    pub fn evaluate(&self, expr: &OclExpr, ctx: &mut EvalContext) -> Result<OclValue, EvalError> {
        match &expr.kind {
            OclExprKind::Literal(lit) => self.eval_literal(lit),
            OclExprKind::SelfRef => self.eval_self(ctx),
            OclExprKind::VariableRef(name) => self.eval_variable(name, ctx),
            OclExprKind::PropertyCall {
                source,
                navigation,
                name,
                args,
            } => self.eval_property_call(source, navigation, name, args, ctx),
            OclExprKind::MessageExpr { .. } => Ok(OclValue::Invalid),
            OclExprKind::CollectionOp {
                source,
                operation,
                args,
            } => self.eval_collection_op(source, operation, args, ctx),
            OclExprKind::IteratorExpr {
                source,
                operation,
                variables,
                accumulator,
                body,
            } => self.eval_iterator(source, operation, variables, accumulator.as_ref(), body, ctx),
            OclExprKind::BinaryOp { op, left, right } => self.eval_binary(op, left, right, ctx),
            OclExprKind::UnaryOp { op, operand } => self.eval_unary(op, operand, ctx),
            OclExprKind::IfExpr {
                condition,
                then_expr,
                else_expr,
            } => self.eval_if(condition, then_expr, else_expr, ctx),
            OclExprKind::LetExpr { bindings, body } => self.eval_let(bindings, body, ctx),
            OclExprKind::TypeOp {
                source,
                operation,
                type_expr,
            } => self.eval_type_op(source, operation, type_expr.as_ref(), ctx),
            OclExprKind::CollectionLiteral { kind, elements } => {
                self.eval_collection_literal(kind, elements, ctx)
            }
            OclExprKind::TupleLiteral(parts) => self.eval_tuple_literal(parts, ctx),
        }
    }

    fn eval_literal(&self, lit: &OclLiteral) -> Result<OclValue, EvalError> {
        Ok(match lit {
            OclLiteral::Boolean(v) => OclValue::Boolean(*v),
            OclLiteral::Integer(v) => OclValue::Integer(*v),
            OclLiteral::Real(v) => OclValue::Real(*v),
            OclLiteral::String(v) => OclValue::String(v.clone()),
            OclLiteral::UnlimitedNatural(v) => OclValue::UnlimitedNatural(*v),
            OclLiteral::Null => OclValue::Null,
            OclLiteral::Invalid => OclValue::Invalid,
        })
    }

    fn eval_self(&self, ctx: &EvalContext) -> Result<OclValue, EvalError> {
        ctx.get_self().cloned().ok_or(EvalError::MissingSelf)
    }

    fn eval_variable(&self, name: &str, ctx: &EvalContext) -> Result<OclValue, EvalError> {
        ctx.get(name)
            .cloned()
            .ok_or_else(|| EvalError::UndefinedVariable(name.to_string()))
    }

    fn eval_property_call(
        &self,
        source: &OclExpr,
        navigation: &NavigationKind,
        name: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let source_value = self.evaluate(source, ctx)?;
        self.eval_property_call_value(source_value, Some(source), navigation, name, args, ctx)
    }

    fn eval_property_call_value(
        &self,
        mut source_value: OclValue,
        source_expr: Option<&OclExpr>,
        navigation: &NavigationKind,
        name: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if matches!(navigation, NavigationKind::Arrow) {
            source_value = coerce_collection(source_value);
        }
        if args.is_empty() {
            if let Some(result) = eval_ocl_any_noargs(name, &source_value) {
                return Ok(result);
            }
            if name == "size" {
                if matches!(navigation, NavigationKind::Arrow) {
                    if let Some(expr) = source_expr {
                        return self.eval_collection_op(expr, &CollectionOp::Size, args, ctx);
                    }
                }
                if matches!(source_value, OclValue::Null) {
                    if let Some(expr) = source_expr {
                        if source_is_string(expr, ctx) || source_is_collection(expr, ctx) {
                            return Ok(OclValue::Invalid);
                        }
                    }
                }
                return source_value.size();
            }
        }
        if matches!(navigation, NavigationKind::Arrow) {
            if let Some(operation) = collection_op_from_name(name) {
                if let Some(expr) = source_expr {
                    return self.eval_collection_op(expr, &operation, args, ctx);
                }
            }
        }
        if let Some(result) = self.eval_primitive_op(name, &source_value, args, ctx) {
            return result;
        }
        if source_value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        if matches!(source_value, OclValue::Null) {
            return Ok(OclValue::Null);
        }

        if !args.is_empty() {
            if let Some(operation) = self.env.lookup_operation(name) {
                if operation.params.len() != args.len() {
                    return Err(EvalError::InvalidOperation(format!(
                        "operation {name} expects {} arguments, got {}",
                        operation.params.len(),
                        args.len()
                    )));
                }
                let mut local = ctx.clone();
                local.set_self(source_value.clone());
                for (param, arg) in operation.params.iter().zip(args.iter()) {
                    let value = self.evaluate(arg, ctx)?;
                    local.add(&param.name, value);
                }
                return self.evaluate(&operation.body, &mut local);
            }
            return Err(EvalError::Unsupported(format!(
                "operation call {name} not found"
            )));
        }

        if let Some(attribute) = self.env.lookup_attribute(name) {
            let mut local = ctx.clone();
            local.set_self(source_value.clone());
            return self.evaluate(&attribute.body, &mut local);
        }

        if matches!(navigation, NavigationKind::Dot) && source_value.is_collection() {
            return self.eval_implicit_collect(&source_value, navigation, name, args, ctx);
        }

        match source_value {
            OclValue::Object(obj) => obj
                .get_property(name)
                .ok_or_else(|| EvalError::InvalidOperation(format!("unknown property: {name}"))),
            OclValue::Tuple(map) => map
                .get(name)
                .cloned()
                .ok_or_else(|| EvalError::InvalidOperation(format!("unknown tuple field: {name}"))),
            _ => Err(EvalError::type_mismatch("Object", source_value.type_name())),
        }
    }

    fn eval_implicit_collect(
        &self,
        source: &OclValue,
        navigation: &NavigationKind,
        name: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let elements = source.as_collection()?;
        let mut results = Vec::with_capacity(elements.len());
        for elem in elements {
            let value = self.eval_property_call_value(
                elem.clone(),
                None,
                navigation,
                name,
                args,
                ctx,
            )?;
            results.push(value);
        }
        let result = collection_for_collect(source, results);
        result.flatten()
    }

    fn eval_primitive_op(
        &self,
        name: &str,
        source: &OclValue,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Option<Result<OclValue, EvalError>> {
        match source {
            OclValue::String(value) => self.eval_string_op(name, value, args, ctx),
            OclValue::Integer(value) => self.eval_integer_op(name, *value, args, ctx),
            OclValue::Real(value) => self.eval_real_op(name, *value, args, ctx),
            OclValue::UnlimitedNatural(value) => {
                self.eval_unlimited_op(name, *value, args, ctx)
            }
            OclValue::Null | OclValue::Invalid => {
                if is_string_op_name(name) || is_numeric_op_name(name) {
                    Some(Ok(OclValue::Invalid))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn eval_string_op(
        &self,
        name: &str,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Option<Result<OclValue, EvalError>> {
        match name {
            "at" => Some(self.string_at(value, args, ctx)),
            "characters" => Some(self.string_characters(value, args)),
            "concat" => Some(self.string_concat(value, args, ctx)),
            "substring" => Some(self.string_substring(value, args, ctx)),
            "tokenize" => Some(self.string_tokenize(value, args, ctx)),
            "toUpper" | "toUpperCase" => Some(Ok(OclValue::String(value.to_uppercase()))),
            "toLower" | "toLowerCase" => Some(Ok(OclValue::String(value.to_lowercase()))),
            "trim" => Some(Ok(OclValue::String(value.trim().to_string()))),
            "startsWith" => Some(self.string_starts_with(value, args, ctx)),
            "endsWith" => Some(self.string_ends_with(value, args, ctx)),
            "indexOf" => Some(self.string_index_of(value, args, ctx)),
            "lastIndexOf" => Some(self.string_last_index_of(value, args, ctx)),
            "replaceAll" => Some(self.string_replace_all(value, args, ctx)),
            "replaceFirst" => Some(self.string_replace_first(value, args, ctx)),
            "substituteAll" => Some(self.string_substitute_all(value, args, ctx)),
            "substituteFirst" => Some(self.string_substitute_first(value, args, ctx)),
            "matches" => Some(self.string_matches(value, args, ctx)),
            "toInteger" => Some(self.string_to_integer(value, args)),
            "toReal" => Some(self.string_to_real(value, args)),
            "toBoolean" => Some(self.string_to_boolean(value, args)),
            _ => None,
        }
    }

    fn eval_integer_op(
        &self,
        name: &str,
        value: i64,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Option<Result<OclValue, EvalError>> {
        match name {
            "abs" => Some(Ok(OclValue::Integer(value.abs()))),
            "div" => Some(self.int_div(value, args, ctx)),
            "mod" => Some(self.int_mod(value, args, ctx)),
            "max" => Some(self.numeric_max(value as f64, true, args, ctx)),
            "min" => Some(self.numeric_min(value as f64, true, args, ctx)),
            "floor" => Some(Ok(OclValue::Integer(value))),
            "round" => Some(Ok(OclValue::Integer(value))),
            "toInteger" => Some(Ok(OclValue::Integer(value))),
            "toReal" => Some(Ok(OclValue::Real(value as f64))),
            _ => None,
        }
    }

    fn eval_real_op(
        &self,
        name: &str,
        value: f64,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Option<Result<OclValue, EvalError>> {
        match name {
            "abs" => Some(Ok(OclValue::Real(value.abs()))),
            "max" => Some(self.numeric_max(value, false, args, ctx)),
            "min" => Some(self.numeric_min(value, false, args, ctx)),
            "floor" => Some(Ok(OclValue::Integer(value.floor() as i64))),
            "round" => Some(Ok(OclValue::Integer((value + 0.5).floor() as i64))),
            "toInteger" => Some(Ok(OclValue::Integer(value.trunc() as i64))),
            "toReal" => Some(Ok(OclValue::Real(value))),
            _ => None,
        }
    }

    fn eval_unlimited_op(
        &self,
        name: &str,
        value: Option<u64>,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Option<Result<OclValue, EvalError>> {
        let value = match value {
            Some(v) => v as i64,
            None => {
                if is_numeric_op_name(name) {
                    return Some(Ok(OclValue::Invalid));
                }
                return None;
            }
        };
        self.eval_integer_op(name, value, args, ctx)
    }

    fn string_arg(
        &self,
        args: &[OclExpr],
        index: usize,
        name: &str,
        ctx: &mut EvalContext,
    ) -> Result<Option<String>, EvalError> {
        let arg = expect_arg(args, index, name)?;
        let value = self.evaluate(arg, ctx)?;
        match value {
            OclValue::String(text) => Ok(Some(text)),
            OclValue::Null | OclValue::Invalid => Ok(None),
            _ => Err(EvalError::type_mismatch("String", value.type_name())),
        }
    }

    fn bool_arg(
        &self,
        args: &[OclExpr],
        index: usize,
        name: &str,
        ctx: &mut EvalContext,
    ) -> Result<Option<bool>, EvalError> {
        let arg = expect_arg(args, index, name)?;
        let value = self.evaluate(arg, ctx)?;
        match value {
            OclValue::Boolean(flag) => Ok(Some(flag)),
            OclValue::Null | OclValue::Invalid => Ok(None),
            _ => Err(EvalError::type_mismatch("Boolean", value.type_name())),
        }
    }

    fn int_arg(
        &self,
        args: &[OclExpr],
        index: usize,
        name: &str,
        ctx: &mut EvalContext,
    ) -> Result<Option<i64>, EvalError> {
        let arg = expect_arg(args, index, name)?;
        let value = self.evaluate(arg, ctx)?;
        match value {
            OclValue::Integer(v) => Ok(Some(v)),
            OclValue::UnlimitedNatural(Some(v)) => Ok(Some(v as i64)),
            OclValue::UnlimitedNatural(None) | OclValue::Null | OclValue::Invalid => Ok(None),
            _ => Err(EvalError::type_mismatch("Integer", value.type_name())),
        }
    }

    fn numeric_arg(
        &self,
        args: &[OclExpr],
        index: usize,
        name: &str,
        ctx: &mut EvalContext,
    ) -> Result<Option<(f64, bool)>, EvalError> {
        let arg = expect_arg(args, index, name)?;
        let value = self.evaluate(arg, ctx)?;
        match value {
            OclValue::Integer(v) => Ok(Some((v as f64, true))),
            OclValue::Real(v) => Ok(Some((v, false))),
            OclValue::UnlimitedNatural(Some(v)) => Ok(Some((v as f64, true))),
            OclValue::UnlimitedNatural(None) | OclValue::Null | OclValue::Invalid => Ok(None),
            _ => Err(EvalError::type_mismatch("Number", value.type_name())),
        }
    }

    fn string_at(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "at expects 1 argument".to_string(),
            ));
        }
        let index = match self.int_arg(args, 0, "at", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let chars: Vec<char> = value.chars().collect();
        if index < 1 || index as usize > chars.len() {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::String(
            chars[(index - 1) as usize].to_string(),
        ))
    }

    fn string_characters(
        &self,
        value: &str,
        args: &[OclExpr],
    ) -> Result<OclValue, EvalError> {
        if !args.is_empty() {
            return Err(EvalError::InvalidOperation(
                "characters expects 0 arguments".to_string(),
            ));
        }
        let items = value
            .chars()
            .map(|ch| OclValue::String(ch.to_string()))
            .collect();
        Ok(OclValue::Sequence(items))
    }

    fn string_concat(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "concat expects 1 argument".to_string(),
            ));
        }
        let other = match self.string_arg(args, 0, "concat", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let mut out = value.to_string();
        out.push_str(&other);
        Ok(OclValue::String(out))
    }

    fn string_substring(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 2 {
            return Err(EvalError::InvalidOperation(
                "substring expects 2 arguments".to_string(),
            ));
        }
        let start = match self.int_arg(args, 0, "substring", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let end = match self.int_arg(args, 1, "substring", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let chars: Vec<char> = value.chars().collect();
        let len = chars.len() as i64;
        if start < 1 || end < 1 || start > end || end > len {
            return Ok(OclValue::Invalid);
        }
        let slice = &chars[(start - 1) as usize..end as usize];
        Ok(OclValue::String(slice.iter().collect()))
    }

    fn string_tokenize(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let (delimiters, return_delimiters) = match args.len() {
            0 => (" \t\n\r\x0c".to_string(), false),
            1 => {
                let delims = match self.string_arg(args, 0, "tokenize", ctx)? {
                    Some(v) => v,
                    None => return Ok(OclValue::Invalid),
                };
                (delims, false)
            }
            2 => {
                let delims = match self.string_arg(args, 0, "tokenize", ctx)? {
                    Some(v) => v,
                    None => return Ok(OclValue::Invalid),
                };
                let return_delims = match self.bool_arg(args, 1, "tokenize", ctx)? {
                    Some(v) => v,
                    None => return Ok(OclValue::Invalid),
                };
                (delims, return_delims)
            }
            _ => {
                return Err(EvalError::InvalidOperation(
                    "tokenize expects 0, 1, or 2 arguments".to_string(),
                ))
            }
        };

        if delimiters.is_empty() {
            if value.is_empty() {
                return Ok(OclValue::Sequence(Vec::new()));
            }
            return Ok(OclValue::Sequence(vec![OclValue::String(
                value.to_string(),
            )]));
        }

        let delim_chars: Vec<char> = delimiters.chars().collect();
        let mut tokens = Vec::new();
        let mut current = String::new();

        for ch in value.chars() {
            if delim_chars.contains(&ch) {
                if !current.is_empty() {
                    tokens.push(OclValue::String(current.clone()));
                    current.clear();
                }
                if return_delimiters {
                    tokens.push(OclValue::String(ch.to_string()));
                }
            } else {
                current.push(ch);
            }
        }

        if !current.is_empty() {
            tokens.push(OclValue::String(current));
        }

        Ok(OclValue::Sequence(tokens))
    }

    fn string_starts_with(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "startsWith expects 1 argument".to_string(),
            ));
        }
        let other = match self.string_arg(args, 0, "startsWith", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        Ok(OclValue::Boolean(value.starts_with(&other)))
    }

    fn string_ends_with(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "endsWith expects 1 argument".to_string(),
            ));
        }
        let other = match self.string_arg(args, 0, "endsWith", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        Ok(OclValue::Boolean(value.ends_with(&other)))
    }

    fn string_index_of(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "indexOf expects 1 argument".to_string(),
            ));
        }
        let needle = match self.string_arg(args, 0, "indexOf", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if needle.is_empty() {
            return Ok(OclValue::Integer(1));
        }
        if let Some(byte_index) = value.find(&needle) {
            let index = value[..byte_index].chars().count() + 1;
            Ok(OclValue::Integer(index as i64))
        } else {
            Ok(OclValue::Integer(0))
        }
    }

    fn string_last_index_of(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "lastIndexOf expects 1 argument".to_string(),
            ));
        }
        let needle = match self.string_arg(args, 0, "lastIndexOf", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if needle.is_empty() {
            let index = value.chars().count() + 1;
            return Ok(OclValue::Integer(index as i64));
        }
        if let Some(byte_index) = value.rfind(&needle) {
            let index = value[..byte_index].chars().count() + 1;
            Ok(OclValue::Integer(index as i64))
        } else {
            Ok(OclValue::Integer(0))
        }
    }

    fn string_replace_all(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        self.regex_replace(value, args, ctx, "replaceAll", true)
    }

    fn string_replace_first(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        self.regex_replace(value, args, ctx, "replaceFirst", false)
    }

    fn string_substitute_all(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 2 {
            return Err(EvalError::InvalidOperation(
                "substituteAll expects 2 arguments".to_string(),
            ));
        }
        let old = match self.string_arg(args, 0, "substituteAll", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let new = match self.string_arg(args, 1, "substituteAll", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if old.is_empty() {
            return Ok(OclValue::String(insert_between(value, &new)));
        }
        Ok(OclValue::String(value.replace(&old, &new)))
    }

    fn string_substitute_first(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 2 {
            return Err(EvalError::InvalidOperation(
                "substituteFirst expects 2 arguments".to_string(),
            ));
        }
        let old = match self.string_arg(args, 0, "substituteFirst", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let new = match self.string_arg(args, 1, "substituteFirst", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if old.is_empty() {
            return Ok(OclValue::String(format!("{new}{value}")));
        }
        if let Some(byte_index) = value.find(&old) {
            let mut out = String::new();
            out.push_str(&value[..byte_index]);
            out.push_str(&new);
            out.push_str(&value[byte_index + old.len()..]);
            Ok(OclValue::String(out))
        } else {
            Ok(OclValue::Invalid)
        }
    }

    fn string_matches(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "matches expects 1 argument".to_string(),
            ));
        }
        let pattern = match self.string_arg(args, 0, "matches", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let wrapped = format!("^(?:{pattern})$");
        let regex = match Regex::new(&wrapped) {
            Ok(regex) => regex,
            Err(_) => return Ok(OclValue::Invalid),
        };
        Ok(OclValue::Boolean(regex.is_match(value)))
    }

    fn string_to_integer(
        &self,
        value: &str,
        args: &[OclExpr],
    ) -> Result<OclValue, EvalError> {
        if !args.is_empty() {
            return Err(EvalError::InvalidOperation(
                "toInteger expects 0 arguments".to_string(),
            ));
        }
        if !is_integer_literal(value) {
            return Ok(OclValue::Invalid);
        }
        match value.parse::<i64>() {
            Ok(v) => Ok(OclValue::Integer(v)),
            Err(_) => Ok(OclValue::Invalid),
        }
    }

    fn string_to_real(
        &self,
        value: &str,
        args: &[OclExpr],
    ) -> Result<OclValue, EvalError> {
        if !args.is_empty() {
            return Err(EvalError::InvalidOperation(
                "toReal expects 0 arguments".to_string(),
            ));
        }
        if !is_real_literal(value) {
            return Ok(OclValue::Invalid);
        }
        match value.parse::<f64>() {
            Ok(v) => Ok(OclValue::Real(v)),
            Err(_) => Ok(OclValue::Invalid),
        }
    }

    fn string_to_boolean(
        &self,
        value: &str,
        args: &[OclExpr],
    ) -> Result<OclValue, EvalError> {
        if !args.is_empty() {
            return Err(EvalError::InvalidOperation(
                "toBoolean expects 0 arguments".to_string(),
            ));
        }
        if value.eq_ignore_ascii_case("true") {
            Ok(OclValue::Boolean(true))
        } else if value.eq_ignore_ascii_case("false") {
            Ok(OclValue::Boolean(false))
        } else {
            Ok(OclValue::Invalid)
        }
    }

    fn int_div(
        &self,
        value: i64,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "div expects 1 argument".to_string(),
            ));
        }
        let divisor = match self.int_arg(args, 0, "div", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if divisor == 0 {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::Integer(value / divisor))
    }

    fn int_mod(
        &self,
        value: i64,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "mod expects 1 argument".to_string(),
            ));
        }
        let divisor = match self.int_arg(args, 0, "mod", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        if divisor == 0 {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::Integer(value % divisor))
    }

    fn numeric_max(
        &self,
        value: f64,
        value_is_int: bool,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "max expects 1 argument".to_string(),
            ));
        }
        let (other, other_is_int) = match self.numeric_arg(args, 0, "max", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let all_int = value_is_int && other_is_int;
        let result = if value >= other { value } else { other };
        if all_int {
            Ok(OclValue::Integer(result as i64))
        } else {
            Ok(OclValue::Real(result))
        }
    }

    fn numeric_min(
        &self,
        value: f64,
        value_is_int: bool,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 1 {
            return Err(EvalError::InvalidOperation(
                "min expects 1 argument".to_string(),
            ));
        }
        let (other, other_is_int) = match self.numeric_arg(args, 0, "min", ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let all_int = value_is_int && other_is_int;
        let result = if value <= other { value } else { other };
        if all_int {
            Ok(OclValue::Integer(result as i64))
        } else {
            Ok(OclValue::Real(result))
        }
    }

    fn regex_replace(
        &self,
        value: &str,
        args: &[OclExpr],
        ctx: &mut EvalContext,
        name: &str,
        replace_all: bool,
    ) -> Result<OclValue, EvalError> {
        if args.len() != 2 {
            return Err(EvalError::InvalidOperation(format!(
                "{name} expects 2 arguments"
            )));
        }
        let pattern = match self.string_arg(args, 0, name, ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let replacement = match self.string_arg(args, 1, name, ctx)? {
            Some(v) => v,
            None => return Ok(OclValue::Invalid),
        };
        let regex = match Regex::new(&pattern) {
            Ok(regex) => regex,
            Err(_) => return Ok(OclValue::Invalid),
        };
        if let Some(max_ref) = max_group_reference(&replacement) {
            let groups = regex.captures_len().saturating_sub(1);
            if max_ref > groups {
                return Ok(OclValue::Invalid);
            }
        }
        let replaced = if replace_all {
            regex.replace_all(value, replacement.as_str())
        } else {
            regex.replace(value, replacement.as_str())
        };
        Ok(OclValue::String(replaced.into_owned()))
    }

    fn eval_collection_op(
        &self,
        source: &OclExpr,
        operation: &CollectionOp,
        args: &[OclExpr],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let source_raw = self.evaluate(source, ctx)?;
        let source_value = coerce_collection_for_op(source, source_raw, ctx);
        match operation {
            CollectionOp::Size => source_value.size(),
            CollectionOp::IsEmpty => source_value.is_empty(),
            CollectionOp::NotEmpty => source_value.not_empty(),
            CollectionOp::Includes => {
                let arg = expect_arg(args, 0, "includes")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.includes(&value)
            }
            CollectionOp::Excludes => {
                let arg = expect_arg(args, 0, "excludes")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.excludes(&value)
            }
            CollectionOp::IncludesAll => {
                let arg = expect_arg(args, 0, "includesAll")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.includes_all(&value)
            }
            CollectionOp::ExcludesAll => {
                let arg = expect_arg(args, 0, "excludesAll")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.excludes_all(&value)
            }
            CollectionOp::Count => {
                let arg = expect_arg(args, 0, "count")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.count(&value)
            }
            CollectionOp::First => source_value.first(),
            CollectionOp::Last => source_value.last(),
            CollectionOp::At => {
                let arg = expect_arg(args, 0, "at")?;
                let value = self.evaluate(arg, ctx)?;
                match value {
                    OclValue::Integer(index) => source_value.at(index),
                    _ => Err(EvalError::type_mismatch("Integer", value.type_name())),
                }
            }
            CollectionOp::IndexOf => {
                let arg = expect_arg(args, 0, "indexOf")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.index_of(&value)
            }
            CollectionOp::AsSet => source_value.as_set(),
            CollectionOp::AsOrderedSet => source_value.as_ordered_set(),
            CollectionOp::AsBag => source_value.as_bag(),
            CollectionOp::AsSequence => source_value.as_sequence(),
            CollectionOp::Flatten => source_value.flatten(),
            CollectionOp::Union => {
                let arg = expect_arg(args, 0, "union")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.union(&value)
            }
            CollectionOp::Intersection => {
                let arg = expect_arg(args, 0, "intersection")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.intersection(&value)
            }
            CollectionOp::Including => {
                let arg = expect_arg(args, 0, "including")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.including(&value)
            }
            CollectionOp::Excluding => {
                let arg = expect_arg(args, 0, "excluding")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.excluding(&value)
            }
            CollectionOp::SymmetricDifference => {
                let arg = expect_arg(args, 0, "symmetricDifference")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.symmetric_difference(&value)
            }
            CollectionOp::Append => {
                let arg = expect_arg(args, 0, "append")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.append(&value)
            }
            CollectionOp::Prepend => {
                let arg = expect_arg(args, 0, "prepend")?;
                let value = self.evaluate(arg, ctx)?;
                source_value.prepend(&value)
            }
            CollectionOp::InsertAt => {
                let idx = expect_arg(args, 0, "insertAt")?;
                let value = expect_arg(args, 1, "insertAt")?;
                let index = self.evaluate(idx, ctx)?;
                let value = self.evaluate(value, ctx)?;
                match index {
                    OclValue::Integer(i) => source_value.insert_at(i, &value),
                    _ => Err(EvalError::type_mismatch("Integer", index.type_name())),
                }
            }
            CollectionOp::SubSequence => {
                let start = expect_arg(args, 0, "subSequence")?;
                let end = expect_arg(args, 1, "subSequence")?;
                let start = self.evaluate(start, ctx)?;
                let end = self.evaluate(end, ctx)?;
                match (start, end) {
                    (OclValue::Integer(s), OclValue::Integer(e)) => source_value.sub_sequence(s, e),
                    (s, _) => Err(EvalError::type_mismatch("Integer", s.type_name())),
                }
            }
            CollectionOp::SubOrderedSet => {
                let start = expect_arg(args, 0, "subOrderedSet")?;
                let end = expect_arg(args, 1, "subOrderedSet")?;
                let start = self.evaluate(start, ctx)?;
                let end = self.evaluate(end, ctx)?;
                match (start, end) {
                    (OclValue::Integer(s), OclValue::Integer(e)) => {
                        source_value.sub_ordered_set(s, e)
                    }
                    (s, _) => Err(EvalError::type_mismatch("Integer", s.type_name())),
                }
            }
            CollectionOp::Reverse => source_value.reverse(),
            CollectionOp::Sum => source_value.sum(),
            CollectionOp::Min => source_value.min(),
            CollectionOp::Max => source_value.max(),
            CollectionOp::Product => {
                let arg = expect_arg(args, 0, "product")?;
                let value = coerce_collection_arg(arg, self.evaluate(arg, ctx)?, ctx);
                source_value.product(&value)
            }
            CollectionOp::SelectByKind => {
                let arg = expect_arg(args, 0, "selectByKind")?;
                let type_expr = type_expr_from_expr(arg)?;
                select_by_kind(self.env, &source_value, &type_expr)
            }
            CollectionOp::SelectByType => {
                let arg = expect_arg(args, 0, "selectByType")?;
                let type_expr = type_expr_from_expr(arg)?;
                select_by_type(self.env, &source_value, &type_expr)
            }
            CollectionOp::SortedBy => {
                if source_value.is_invalid() {
                    return Ok(OclValue::Invalid);
                }
                if matches!(source_value, OclValue::Null) {
                    return Ok(OclValue::Null);
                }
                let arg = expect_arg(args, 0, "sortedBy")?;
                let values = source_value.as_collection()?;
                if values.iter().any(|value| value.is_invalid()) {
                    return Ok(OclValue::Invalid);
                }
                let mut pairs = Vec::new();
                for elem in values {
                    let key = ctx.with_self(elem.clone(), |ctx| self.evaluate(arg, ctx))?;
                    if key.is_invalid() || matches!(key, OclValue::Null) {
                        return Ok(OclValue::Invalid);
                    }
                    pairs.push((elem.clone(), key));
                }
                pairs.sort_by(|a, b| compare_values(&a.1, &b.1));
                Ok(OclValue::Sequence(pairs.into_iter().map(|(elem, _)| elem).collect()))
            }
        }
    }

    fn eval_iterator(
        &self,
        source: &OclExpr,
        operation: &IteratorOp,
        variables: &[IteratorVar],
        accumulator: Option<&IterateAccumulator>,
        body: &OclExpr,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let collection = coerce_collection(self.evaluate(source, ctx)?);
        if collection.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let elements = collection.as_collection()?;
        let iter_var = variables.first();
        let iter_var_name = iter_var.map(|var| var.name.as_str());
        let iter_var_type = iter_var
            .and_then(|var| var.type_expr.as_ref())
            .map(type_expr_to_type);
        let acc_name = accumulator.map(|acc| acc.name.as_str());
        let acc_type = accumulator
            .and_then(|acc| acc.type_expr.as_ref())
            .map(type_expr_to_type);
        let eval_body = |ctx: &mut EvalContext, elem: &OclValue| -> Result<OclValue, EvalError> {
            if let Some(name) = iter_var_name {
                ctx.with_binding_typed(name, elem.clone(), iter_var_type.clone(), |ctx| {
                    self.evaluate(body, ctx)
                })
            } else {
                ctx.with_self(elem.clone(), |ctx| self.evaluate(body, ctx))
            }
        };

        match operation {
            IteratorOp::ForAll => {
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(false) => return Ok(OclValue::Boolean(false)),
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        OclValue::Boolean(true) => {}
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(OclValue::Boolean(true))
                }
            }
            IteratorOp::Exists => {
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(true) => return Ok(OclValue::Boolean(true)),
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        OclValue::Boolean(false) => {}
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(OclValue::Boolean(false))
                }
            }
            IteratorOp::Select => {
                let mut selected = Vec::new();
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(true) => selected.push(elem.clone()),
                        OclValue::Boolean(false) => {}
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(collection_from_source(&collection, selected))
                }
            }
            IteratorOp::Reject => {
                let mut selected = Vec::new();
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(false) => selected.push(elem.clone()),
                        OclValue::Boolean(true) => {}
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(collection_from_source(&collection, selected))
                }
            }
            IteratorOp::Collect | IteratorOp::CollectNested => {
                let mut collected = Vec::new();
                for elem in elements {
                    let result = eval_body(ctx, elem)?;
                    collected.push(result);
                }
                let result = collection_for_collect(&collection, collected);
                if matches!(operation, IteratorOp::Collect) {
                    result.flatten()
                } else {
                    Ok(result)
                }
            }
            IteratorOp::IsUnique => {
                let mut seen = Vec::new();
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;
                    if result.is_invalid() || matches!(result, OclValue::Null) {
                        saw_invalid = true;
                        continue;
                    }
                    let key = result.hash_key();
                    if seen.contains(&key) {
                        return Ok(OclValue::Boolean(false));
                    }
                    seen.push(key);
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(OclValue::Boolean(true))
                }
            }
            IteratorOp::One => {
                let mut count = 0;
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(true) => {
                            count += 1;
                            if count > 1 {
                                return Ok(OclValue::Boolean(false));
                            }
                        }
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        OclValue::Boolean(false) => {}
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(OclValue::Boolean(count == 1))
                }
            }
            IteratorOp::Any => {
                let mut saw_invalid = false;
                for elem in elements {
                    let result = eval_body(ctx, elem)?;

                    match result {
                        OclValue::Boolean(true) => return Ok(elem.clone()),
                        OclValue::Invalid | OclValue::Null => saw_invalid = true,
                        OclValue::Boolean(false) => {}
                        other => {
                            return Err(EvalError::type_mismatch(
                                "Boolean",
                                other.type_name(),
                            ))
                        }
                    }
                }
                if saw_invalid {
                    Ok(OclValue::Invalid)
                } else {
                    Ok(OclValue::Null)
                }
            }
            IteratorOp::SortedBy => {
                let mut pairs = Vec::new();
                for elem in elements {
                    let key = eval_body(ctx, elem)?;
                    if key.is_invalid() || matches!(key, OclValue::Null) {
                        return Ok(OclValue::Invalid);
                    }
                    pairs.push((elem.clone(), key));
                }
                pairs.sort_by(|a, b| compare_values(&a.1, &b.1));
                Ok(OclValue::Sequence(pairs.into_iter().map(|(elem, _)| elem).collect()))
            }
            IteratorOp::Closure => {
                use std::collections::{HashSet, VecDeque};

                let mut queue: VecDeque<OclValue> = elements.iter().cloned().collect();
                let mut seen = HashSet::new();
                let mut result = Vec::new();
                while let Some(elem) = queue.pop_front() {
                    let key = elem.hash_key();
                    if seen.insert(key) {
                        result.push(elem.clone());
                    }
                    let next = eval_body(ctx, &elem)?;
                    if next.is_invalid() {
                        return Ok(OclValue::Invalid);
                    }
                    let next = coerce_collection(next);
                    if next.is_invalid() {
                        return Ok(OclValue::Invalid);
                    }
                    for value in next.as_collection()? {
                        let key = value.hash_key();
                        if !seen.contains(&key) {
                            queue.push_back(value.clone());
                        }
                    }
                }
                Ok(OclValue::Set(result))
            }
            IteratorOp::Iterate => {
                let accumulator = accumulator.ok_or_else(|| {
                    EvalError::InvalidOperation("iterate requires an accumulator".to_string())
                })?;
                let mut acc = self.evaluate(accumulator.init.as_ref(), ctx)?;
                if acc.is_invalid() {
                    return Ok(OclValue::Invalid);
                }
                for elem in elements {
                    let next = if let Some(name) = iter_var_name {
                        ctx.with_binding_typed(name, elem.clone(), iter_var_type.clone(), |ctx| {
                            if let Some(acc_name) = acc_name {
                                ctx.with_binding_typed(
                                    acc_name,
                                    acc.clone(),
                                    acc_type.clone(),
                                    |ctx| self.evaluate(body, ctx),
                                )
                            } else {
                                self.evaluate(body, ctx)
                            }
                        })
                    } else if let Some(acc_name) = acc_name {
                        ctx.with_self(elem.clone(), |ctx| {
                            ctx.with_binding_typed(
                                acc_name,
                                acc.clone(),
                                acc_type.clone(),
                                |ctx| self.evaluate(body, ctx),
                            )
                        })
                    } else {
                        ctx.with_self(elem.clone(), |ctx| self.evaluate(body, ctx))
                    }?;
                    if next.is_invalid() {
                        return Ok(OclValue::Invalid);
                    }
                    acc = next;
                }
                Ok(acc)
            }
        }
    }

    fn eval_binary(
        &self,
        op: &BinaryOp,
        left: &OclExpr,
        right: &OclExpr,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let left_value = self.evaluate(left, ctx)?;
        let right_value = self.evaluate(right, ctx)?;

        match op {
            BinaryOp::Eq => Ok(left_value.ocl_equals(&right_value)),
            BinaryOp::Neq => match left_value.ocl_equals(&right_value) {
                OclValue::Boolean(value) => Ok(OclValue::Boolean(!value)),
                other => Ok(other),
            },
            BinaryOp::And | BinaryOp::Or | BinaryOp::Xor | BinaryOp::Implies => {
                if left_value.is_invalid() || right_value.is_invalid() {
                    return Ok(OclValue::Invalid);
                }
                if matches!(left_value, OclValue::Null) || matches!(right_value, OclValue::Null) {
                    if (matches!(left_value, OclValue::Null) && expr_is_typed_boolean(left, ctx))
                        || (matches!(right_value, OclValue::Null)
                            && expr_is_typed_boolean(right, ctx))
                    {
                        return Ok(OclValue::Invalid);
                    }
                    return Ok(OclValue::Null);
                }
                let l = bool_value(&left_value)?;
                let r = bool_value(&right_value)?;
                let result = match op {
                    BinaryOp::And => l && r,
                    BinaryOp::Or => l || r,
                    BinaryOp::Xor => l ^ r,
                    BinaryOp::Implies => !l || r,
                    _ => false,
                };
                Ok(OclValue::Boolean(result))
            }
            BinaryOp::Add => {
                if matches!(left_value, OclValue::String(_))
                    || matches!(right_value, OclValue::String(_))
                {
                    eval_string_add(&left_value, &right_value)
                } else {
                    eval_numeric(op, &left_value, &right_value)
                }
            }
            BinaryOp::Sub => {
                if let Some(result) = eval_collection_sub(&left_value, &right_value) {
                    result
                } else {
                    eval_numeric(op, &left_value, &right_value)
                }
            }
            BinaryOp::Mul | BinaryOp::Div | BinaryOp::IntDiv | BinaryOp::Mod => {
                eval_numeric(op, &left_value, &right_value)
            }
            BinaryOp::Lt
            | BinaryOp::Lte
            | BinaryOp::Gt
            | BinaryOp::Gte => eval_compare(op, &left_value, &right_value),
        }
    }

    fn eval_unary(
        &self,
        op: &UnaryOp,
        operand: &OclExpr,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let value = self.evaluate(operand, ctx)?;
        if value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        match op {
            UnaryOp::Not => {
                if matches!(value, OclValue::Null) && expr_is_typed_boolean(operand, ctx) {
                    return Ok(OclValue::Invalid);
                }
                value.not()
            }
            UnaryOp::Neg => match value {
                OclValue::Null => Ok(OclValue::Invalid),
                OclValue::Integer(v) => Ok(OclValue::Integer(-v)),
                OclValue::Real(v) => Ok(OclValue::Real(-v)),
                OclValue::UnlimitedNatural(_) => Ok(OclValue::Invalid),
                _ => Err(EvalError::type_mismatch("Number", value.type_name())),
            }
        }
    }

    fn eval_if(
        &self,
        condition: &OclExpr,
        then_expr: &OclExpr,
        else_expr: &OclExpr,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let value = self.evaluate(condition, ctx)?;
        if value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        match value {
            OclValue::Boolean(true) => self.evaluate(then_expr, ctx),
            OclValue::Boolean(false) => self.evaluate(else_expr, ctx),
            OclValue::Null => Ok(OclValue::Null),
            _ => Err(EvalError::type_mismatch("Boolean", value.type_name())),
        }
    }

    fn eval_let(
        &self,
        bindings: &[LetBinding],
        body: &OclExpr,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let mut previous = Vec::new();
        for binding in bindings {
            let value = self.evaluate(&binding.value, ctx)?;
            let prev = ctx.get(&binding.name).cloned();
            let prev_type = ctx.get_type(&binding.name).cloned();
            previous.push((binding.name.clone(), prev, prev_type));
            if let Some(type_expr) = &binding.type_expr {
                let ty = type_expr_to_type(type_expr);
                ctx.replace_typed(&binding.name, value, ty);
            } else {
                ctx.replace(&binding.name, value);
                ctx.remove_type(&binding.name);
            }
        }

        let result = self.evaluate(body, ctx);

        for (name, prev, prev_type) in previous.into_iter().rev() {
            ctx.remove(&name);
            if let Some(value) = prev {
                if let Some(ty) = prev_type {
                    ctx.add_typed(&name, value, ty);
                } else {
                    ctx.add(&name, value);
                }
            }
        }

        result
    }

    fn eval_type_op(
        &self,
        source: &OclExpr,
        operation: &TypeOp,
        type_expr: Option<&TypeExpr>,
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let value = self.evaluate(source, ctx)?;
        match operation {
            TypeOp::OclIsUndefined => Ok(OclValue::Boolean(matches!(value, OclValue::Null | OclValue::Invalid))),
            TypeOp::OclIsInvalid => Ok(OclValue::Boolean(matches!(value, OclValue::Invalid))),
            TypeOp::OclIsKindOf => {
                let target = type_expr.ok_or_else(|| {
                    EvalError::InvalidOperation("missing type expression".to_string())
                })?;
                Ok(OclValue::Boolean(is_kind_of(self.env, &value, target)))
            }
            TypeOp::OclIsTypeOf => {
                let target = type_expr.ok_or_else(|| {
                    EvalError::InvalidOperation("missing type expression".to_string())
                })?;
                Ok(OclValue::Boolean(is_type_of(self.env, &value, target)))
            }
            TypeOp::OclAsType => {
                let target = type_expr.ok_or_else(|| {
                    EvalError::InvalidOperation("missing type expression".to_string())
                })?;
                if value.is_invalid() {
                    return Ok(OclValue::Invalid);
                }
                if matches!(value, OclValue::Null) {
                    return Ok(OclValue::Null);
                }
                if is_kind_of(self.env, &value, target) {
                    Ok(value)
                } else {
                    Ok(OclValue::Invalid)
                }
            }
        }
    }

    fn eval_collection_literal(
        &self,
        kind: &CollectionKind,
        elements: &[CollectionElement],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let mut values = Vec::new();
        for element in elements {
            match element {
                CollectionElement::Item(expr) => values.push(self.evaluate(expr, ctx)?),
                CollectionElement::Range { start, end } => {
                    let start = self.evaluate(start, ctx)?;
                    let end = self.evaluate(end, ctx)?;
                    match (start, end) {
                        (OclValue::Integer(a), OclValue::Integer(b)) => {
                            if a <= b {
                                for v in a..=b {
                                    values.push(OclValue::Integer(v));
                                }
                            } else {
                                for v in (b..=a).rev() {
                                    values.push(OclValue::Integer(v));
                                }
                            }
                        }
                        (s, _) => {
                            return Err(EvalError::type_mismatch("Integer", s.type_name()))
                        }
                    }
                }
            }
        }

        let result = match kind {
            CollectionKind::Collection | CollectionKind::Sequence => OclValue::Sequence(values),
            CollectionKind::Bag => OclValue::Bag(values),
            CollectionKind::Set => unique_collection(values, false),
            CollectionKind::OrderedSet => unique_collection(values, true),
        };
        Ok(result)
    }

    fn eval_tuple_literal(
        &self,
        parts: &[TuplePart],
        ctx: &mut EvalContext,
    ) -> Result<OclValue, EvalError> {
        let mut values = HashMap::new();
        for part in parts {
            let value = self.evaluate(&part.value, ctx)?;
            values.insert(part.name.clone(), value);
        }
        Ok(OclValue::Tuple(values))
    }
}

fn expect_arg<'a>(args: &'a [OclExpr], index: usize, name: &str) -> Result<&'a OclExpr, EvalError> {
    args.get(index).ok_or_else(|| {
        EvalError::InvalidOperation(format!("missing argument {index} for {name}"))
    })
}

fn bool_value(value: &OclValue) -> Result<bool, EvalError> {
    match value {
        OclValue::Boolean(v) => Ok(*v),
        _ => Err(EvalError::type_mismatch("Boolean", value.type_name())),
    }
}

fn eval_string_add(left: &OclValue, right: &OclValue) -> Result<OclValue, EvalError> {
    if left.is_invalid() || right.is_invalid() {
        return Ok(OclValue::Invalid);
    }
    if matches!(left, OclValue::Null) || matches!(right, OclValue::Null) {
        return Ok(OclValue::Invalid);
    }
    match (left, right) {
        (OclValue::String(a), OclValue::String(b)) => {
            let mut out = a.clone();
            out.push_str(b);
            Ok(OclValue::String(out))
        }
        (OclValue::String(_), other) => Err(EvalError::type_mismatch("String", other.type_name())),
        (other, _) => Err(EvalError::type_mismatch("String", other.type_name())),
    }
}

fn eval_collection_sub(left: &OclValue, right: &OclValue) -> Option<Result<OclValue, EvalError>> {
    if !matches!(left, OclValue::Set(_) | OclValue::OrderedSet(_)) {
        return None;
    }
    if left.is_invalid() || right.is_invalid() {
        return Some(Ok(OclValue::Invalid));
    }
    if matches!(left, OclValue::Null) || matches!(right, OclValue::Null) {
        return Some(Ok(OclValue::Invalid));
    }
    if !right.is_collection() {
        return None;
    }
    let left_elems = match left.as_collection() {
        Ok(items) => items,
        Err(err) => return Some(Err(err)),
    };
    let right_elems = match right.as_collection() {
        Ok(items) => items,
        Err(err) => return Some(Err(err)),
    };
    if left_elems.iter().any(|e| e.is_invalid()) || right_elems.iter().any(|e| e.is_invalid()) {
        return Some(Ok(OclValue::Invalid));
    }
    let mut result = Vec::new();
    for elem in left_elems {
        let exists = right_elems
            .iter()
            .any(|r| r.ocl_equals(elem).as_bool() == Some(true));
        if !exists {
            result.push(elem.clone());
        }
    }
    Some(Ok(OclValue::Set(result)))
}

fn insert_between(value: &str, replacement: &str) -> String {
    if value.is_empty() {
        return replacement.to_string();
    }
    let mut out = String::new();
    out.push_str(replacement);
    for ch in value.chars() {
        out.push(ch);
        out.push_str(replacement);
    }
    out
}

fn max_group_reference(replacement: &str) -> Option<usize> {
    let mut max_ref: Option<usize> = None;
    let mut chars = replacement.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '$' {
            continue;
        }
        if let Some('$') = chars.peek() {
            chars.next();
            continue;
        }
        let mut digits = String::new();
        while let Some(next) = chars.peek() {
            if next.is_ascii_digit() {
                digits.push(*next);
                chars.next();
            } else {
                break;
            }
        }
        if digits.is_empty() {
            continue;
        }
        if let Ok(value) = digits.parse::<usize>() {
            max_ref = Some(max_ref.map_or(value, |current| current.max(value)));
        }
    }
    max_ref
}

fn is_integer_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
        if i == bytes.len() {
            return false;
        }
    }
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            return false;
        }
        i += 1;
    }
    true
}

fn is_real_literal(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let mut i = 0;
    if bytes[i] == b'+' || bytes[i] == b'-' {
        i += 1;
        if i == bytes.len() {
            return false;
        }
    }
    let mut digits_before = 0;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        digits_before += 1;
        i += 1;
    }
    let mut has_dot = false;
    let mut digits_after = 0;
    if i < bytes.len() && bytes[i] == b'.' {
        has_dot = true;
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            digits_after += 1;
            i += 1;
        }
    }
    if digits_before == 0 {
        return false;
    }
    if has_dot && digits_after == 0 {
        return false;
    }
    if i < bytes.len() {
        if bytes[i] != b'e' && bytes[i] != b'E' {
            return false;
        }
        i += 1;
        if i == bytes.len() {
            return false;
        }
        if bytes[i] == b'+' || bytes[i] == b'-' {
            i += 1;
            if i == bytes.len() {
                return false;
            }
        }
        let exp_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if exp_start == i {
            return false;
        }
    }
    i == bytes.len()
}

fn eval_numeric(op: &BinaryOp, left: &OclValue, right: &OclValue) -> Result<OclValue, EvalError> {
    if left.is_invalid() || right.is_invalid() {
        return Ok(OclValue::Invalid);
    }
    if matches!(left, OclValue::Null) || matches!(right, OclValue::Null) {
        return Ok(OclValue::Invalid);
    }
    let left = match left {
        OclValue::Integer(a) => (*a as f64, true),
        OclValue::Real(a) => (*a, false),
        OclValue::UnlimitedNatural(Some(a)) => (*a as f64, true),
        OclValue::UnlimitedNatural(None) => return Ok(OclValue::Invalid),
        _ => return Err(EvalError::type_mismatch("Number", left.type_name())),
    };
    let right = match right {
        OclValue::Integer(b) => (*b as f64, true),
        OclValue::Real(b) => (*b, false),
        OclValue::UnlimitedNatural(Some(b)) => (*b as f64, true),
        OclValue::UnlimitedNatural(None) => return Ok(OclValue::Invalid),
        _ => return Err(EvalError::type_mismatch("Number", right.type_name())),
    };

    let (a, a_int) = left;
    let (b, b_int) = right;
    let all_integer = a_int && b_int;

    match op {
        BinaryOp::Add => {
            if all_integer {
                Ok(OclValue::Integer((a as i64) + (b as i64)))
            } else {
                Ok(OclValue::Real(a + b))
            }
        }
        BinaryOp::Sub => {
            if all_integer {
                Ok(OclValue::Integer((a as i64) - (b as i64)))
            } else {
                Ok(OclValue::Real(a - b))
            }
        }
        BinaryOp::Mul => {
            if all_integer {
                Ok(OclValue::Integer((a as i64) * (b as i64)))
            } else {
                Ok(OclValue::Real(a * b))
            }
        }
        BinaryOp::Div => {
            if b == 0.0 {
                return Ok(OclValue::Invalid);
            }
            Ok(OclValue::Real(a / b))
        }
        BinaryOp::IntDiv => {
            if !all_integer {
                return Err(EvalError::type_mismatch("Integer", "Real"));
            }
            if b == 0.0 {
                return Ok(OclValue::Invalid);
            }
            Ok(OclValue::Integer((a as i64) / (b as i64)))
        }
        BinaryOp::Mod => {
            if b == 0.0 {
                return Ok(OclValue::Invalid);
            }
            if all_integer {
                Ok(OclValue::Integer((a as i64) % (b as i64)))
            } else {
                Ok(OclValue::Real(a % b))
            }
        }
        _ => Err(EvalError::Unsupported("unsupported numeric op".to_string())),
    }
}

fn eval_compare(op: &BinaryOp, left: &OclValue, right: &OclValue) -> Result<OclValue, EvalError> {
    if left.is_invalid() || right.is_invalid() {
        return Ok(OclValue::Invalid);
    }
    if matches!(left, OclValue::Null) || matches!(right, OclValue::Null) {
        return Ok(OclValue::Invalid);
    }
    if let (OclValue::String(a), OclValue::String(b)) = (left, right) {
        let result = match op {
            BinaryOp::Lt => a < b,
            BinaryOp::Lte => a <= b,
            BinaryOp::Gt => a > b,
            BinaryOp::Gte => a >= b,
            _ => false,
        };
        return Ok(OclValue::Boolean(result));
    }
    let (a, b) = match (left, right) {
        (OclValue::Integer(a), OclValue::Integer(b)) => (*a as f64, *b as f64),
        (OclValue::Real(a), OclValue::Real(b)) => (*a, *b),
        (OclValue::Integer(a), OclValue::Real(b)) => (*a as f64, *b),
        (OclValue::Real(a), OclValue::Integer(b)) => (*a, *b as f64),
        (OclValue::UnlimitedNatural(Some(a)), OclValue::UnlimitedNatural(Some(b))) => {
            (*a as f64, *b as f64)
        }
        (OclValue::UnlimitedNatural(Some(a)), OclValue::Integer(b)) => (*a as f64, *b as f64),
        (OclValue::Integer(a), OclValue::UnlimitedNatural(Some(b))) => (*a as f64, *b as f64),
        (OclValue::UnlimitedNatural(Some(a)), OclValue::Real(b)) => (*a as f64, *b),
        (OclValue::Real(a), OclValue::UnlimitedNatural(Some(b))) => (*a, *b as f64),
        (OclValue::UnlimitedNatural(None), _) | (_, OclValue::UnlimitedNatural(None)) => {
            return Ok(OclValue::Invalid)
        }
        _ => return Err(EvalError::type_mismatch("Number", left.type_name())),
    };

    let result = match op {
        BinaryOp::Lt => a < b,
        BinaryOp::Lte => a <= b,
        BinaryOp::Gt => a > b,
        BinaryOp::Gte => a >= b,
        _ => false,
    };

    Ok(OclValue::Boolean(result))
}

fn unique_collection(values: Vec<OclValue>, ordered: bool) -> OclValue {
    let mut result: Vec<OclValue> = Vec::new();
    for value in values {
        if !result.iter().any(|e| e.ocl_equals(&value).as_bool() == Some(true)) {
            result.push(value);
        } else if ordered {
            continue;
        }
    }
    if ordered {
        OclValue::OrderedSet(result)
    } else {
        OclValue::Set(result)
    }
}

fn collection_from_source(source: &OclValue, elements: Vec<OclValue>) -> OclValue {
    match source {
        OclValue::Set(_) => OclValue::Set(elements),
        OclValue::OrderedSet(_) => OclValue::OrderedSet(elements),
        OclValue::Bag(_) => OclValue::Bag(elements),
        OclValue::Sequence(_) => OclValue::Sequence(elements),
        _ => OclValue::Sequence(elements),
    }
}

fn collection_for_collect(source: &OclValue, elements: Vec<OclValue>) -> OclValue {
    match source {
        OclValue::OrderedSet(_) | OclValue::Sequence(_) => OclValue::Sequence(elements),
        _ => OclValue::Bag(elements),
    }
}

fn coerce_collection(value: OclValue) -> OclValue {
    match value {
        OclValue::Set(_) | OclValue::OrderedSet(_) | OclValue::Bag(_) | OclValue::Sequence(_) => {
            value
        }
        OclValue::Invalid => OclValue::Invalid,
        OclValue::Null => OclValue::Set(Vec::new()),
        other => OclValue::Set(vec![other]),
    }
}

fn coerce_collection_for_op(source: &OclExpr, value: OclValue, ctx: &EvalContext) -> OclValue {
    match value {
        OclValue::Set(_) | OclValue::OrderedSet(_) | OclValue::Bag(_) | OclValue::Sequence(_) => {
            value
        }
        OclValue::Invalid => OclValue::Invalid,
        OclValue::Null => {
            if source_is_collection(source, ctx) {
                OclValue::Invalid
            } else {
                OclValue::Set(Vec::new())
            }
        }
        other => OclValue::Set(vec![other]),
    }
}

fn coerce_collection_arg(expr: &OclExpr, value: OclValue, ctx: &EvalContext) -> OclValue {
    match value {
        OclValue::Null => {
            if source_is_collection(expr, ctx) {
                OclValue::Invalid
            } else {
                OclValue::Null
            }
        }
        other => other,
    }
}

fn source_is_collection(expr: &OclExpr, ctx: &EvalContext) -> bool {
    match &expr.kind {
        OclExprKind::VariableRef(name) => ctx
            .get_type(name)
            .map(is_collection_type)
            .unwrap_or(false),
        _ => false,
    }
}

fn source_is_string(expr: &OclExpr, ctx: &EvalContext) -> bool {
    match &expr.kind {
        OclExprKind::VariableRef(name) => matches!(ctx.get_type(name), Some(OclType::String)),
        _ => false,
    }
}

fn expr_is_typed_boolean(expr: &OclExpr, ctx: &EvalContext) -> bool {
    match &expr.kind {
        OclExprKind::VariableRef(name) => matches!(ctx.get_type(name), Some(OclType::Boolean)),
        _ => false,
    }
}

fn is_collection_type(ty: &OclType) -> bool {
    matches!(
        ty,
        OclType::Collection(_)
            | OclType::Set(_)
            | OclType::OrderedSet(_)
            | OclType::Bag(_)
            | OclType::Sequence(_)
    )
}

fn eval_ocl_any_noargs(name: &str, value: &OclValue) -> Option<OclValue> {
    match name {
        "oclAsSet" => Some(ocl_as_set_value(value)),
        "oclIsUndefined" => Some(OclValue::Boolean(matches!(
            value,
            OclValue::Null | OclValue::Invalid
        ))),
        "oclIsInvalid" => Some(OclValue::Boolean(matches!(value, OclValue::Invalid))),
        "toString" => Some(ocl_to_string(value)),
        _ => None,
    }
}

fn ocl_as_set_value(value: &OclValue) -> OclValue {
    match value {
        OclValue::Invalid => OclValue::Invalid,
        OclValue::Null => OclValue::Set(Vec::new()),
        _ => OclValue::Set(vec![value.clone()]),
    }
}

fn ocl_to_string(value: &OclValue) -> OclValue {
    let text = match value {
        OclValue::Boolean(v) => v.to_string(),
        OclValue::Integer(v) => v.to_string(),
        OclValue::Real(v) => {
            let raw = format!("{v}");
            if raw.contains('.') || raw.contains('e') || raw.contains('E') {
                raw
            } else {
                format!("{raw}.0")
            }
        }
        OclValue::String(v) => v.clone(),
        OclValue::UnlimitedNatural(Some(v)) => v.to_string(),
        OclValue::UnlimitedNatural(None) => "*".to_string(),
        OclValue::Null => "null".to_string(),
        OclValue::Invalid => "invalid".to_string(),
        OclValue::EnumLiteral { literal, .. } => literal.clone(),
        other => other.type_name(),
    };
    OclValue::String(text)
}

fn is_string_op_name(name: &str) -> bool {
    matches!(
        name,
        "at"
            | "characters"
            | "concat"
            | "substring"
            | "tokenize"
            | "toUpper"
            | "toUpperCase"
            | "toLower"
            | "toLowerCase"
            | "trim"
            | "startsWith"
            | "endsWith"
            | "indexOf"
            | "lastIndexOf"
            | "replaceAll"
            | "replaceFirst"
            | "substituteAll"
            | "substituteFirst"
            | "matches"
            | "toInteger"
            | "toReal"
            | "toBoolean"
    )
}

fn is_numeric_op_name(name: &str) -> bool {
    matches!(
        name,
        "abs" | "div" | "mod" | "max" | "min" | "floor" | "round" | "toInteger" | "toReal"
    )
}

fn collection_op_from_name(name: &str) -> Option<CollectionOp> {
    let op = match name {
        "size" => CollectionOp::Size,
        "isEmpty" => CollectionOp::IsEmpty,
        "notEmpty" => CollectionOp::NotEmpty,
        "count" => CollectionOp::Count,
        "includes" => CollectionOp::Includes,
        "excludes" => CollectionOp::Excludes,
        "includesAll" => CollectionOp::IncludesAll,
        "excludesAll" => CollectionOp::ExcludesAll,
        "sum" => CollectionOp::Sum,
        "min" => CollectionOp::Min,
        "max" => CollectionOp::Max,
        "product" => CollectionOp::Product,
        "selectByKind" => CollectionOp::SelectByKind,
        "selectByType" => CollectionOp::SelectByType,
        "first" => CollectionOp::First,
        "last" => CollectionOp::Last,
        "at" => CollectionOp::At,
        "indexOf" => CollectionOp::IndexOf,
        "asSet" => CollectionOp::AsSet,
        "asOrderedSet" => CollectionOp::AsOrderedSet,
        "asBag" => CollectionOp::AsBag,
        "asSequence" => CollectionOp::AsSequence,
        "flatten" => CollectionOp::Flatten,
        "union" => CollectionOp::Union,
        "intersection" => CollectionOp::Intersection,
        "including" => CollectionOp::Including,
        "excluding" => CollectionOp::Excluding,
        "symmetricDifference" => CollectionOp::SymmetricDifference,
        "append" => CollectionOp::Append,
        "prepend" => CollectionOp::Prepend,
        "insertAt" => CollectionOp::InsertAt,
        "subSequence" => CollectionOp::SubSequence,
        "subOrderedSet" => CollectionOp::SubOrderedSet,
        "reverse" => CollectionOp::Reverse,
        "sortedBy" => CollectionOp::SortedBy,
        _ => return None,
    };
    Some(op)
}

fn is_kind_of<M: Metamodel>(env: &Environment<M>, value: &OclValue, target: &TypeExpr) -> bool {
    let target_type = type_expr_to_type(target);
    let value_type = value.ocl_type();
    if matches!(value, OclValue::UnlimitedNatural(None)) {
        return matches!(target_type, OclType::UnlimitedNatural | OclType::OclAny);
    }
    if matches!(target_type, OclType::UnlimitedNatural) {
        return match value {
            OclValue::UnlimitedNatural(_) => true,
            OclValue::Integer(v) => *v >= 0,
            _ => false,
        };
    }
    if value_type.conforms_to_basic(&target_type) {
        return true;
    }

    match (value_type, target_type) {
        (OclType::Classifier(sub), OclType::Classifier(sup)) => {
            let model = env.metamodel();
            match (model.get_classifier(&sub), model.get_classifier(&sup)) {
                (Some(sub_t), Some(sup_t)) => model.conforms_to(&sub_t, &sup_t),
                _ => sub == sup,
            }
        }
        _ => false,
    }
}

fn is_type_of<M: Metamodel>(env: &Environment<M>, value: &OclValue, target: &TypeExpr) -> bool {
    let target_type = type_expr_to_type(target);
    let value_type = value.ocl_type();
    if matches!(target_type, OclType::UnlimitedNatural) {
        return match value {
            OclValue::UnlimitedNatural(_) => true,
            OclValue::Integer(v) => *v >= 0,
            _ => false,
        };
    }
    match (value_type, target_type) {
        (OclType::Classifier(sub), OclType::Classifier(sup)) => {
            let model = env.metamodel();
            match (model.get_classifier(&sub), model.get_classifier(&sup)) {
                (Some(sub_t), Some(sup_t)) => sub_t == sup_t,
                _ => sub == sup,
            }
        }
        (a, b) => a == b,
    }
}

fn type_expr_to_type(expr: &TypeExpr) -> OclType {
    match expr {
        TypeExpr::Primitive(name) => match name.as_str() {
            "Boolean" => OclType::Boolean,
            "Integer" => OclType::Integer,
            "Real" => OclType::Real,
            "String" => OclType::String,
            "UnlimitedNatural" => OclType::UnlimitedNatural,
            "OclAny" => OclType::OclAny,
            "OclVoid" => OclType::OclVoid,
            "OclInvalid" => OclType::OclInvalid,
            _ => OclType::Classifier(name.clone()),
        },
        TypeExpr::Collection { kind, element } => {
            let inner = element
                .as_ref()
                .map(|ty| type_expr_to_type(ty))
                .unwrap_or(OclType::OclAny);
            let boxed = Box::new(inner);
            match kind {
                CollectionKind::Collection => OclType::Collection(boxed),
                CollectionKind::Set => OclType::Set(boxed),
                CollectionKind::OrderedSet => OclType::OrderedSet(boxed),
                CollectionKind::Bag => OclType::Bag(boxed),
                CollectionKind::Sequence => OclType::Sequence(boxed),
            }
        }
        TypeExpr::Tuple(parts) => OclType::Tuple(
            parts
                .iter()
                .map(|(name, ty)| (name.clone(), type_expr_to_type(ty)))
                .collect(),
        ),
        TypeExpr::Path(parts) => OclType::Classifier(parts.join("::")),
    }
}

fn type_expr_from_expr(expr: &OclExpr) -> Result<TypeExpr, EvalError> {
    match &expr.kind {
        OclExprKind::VariableRef(name) => Ok(type_expr_from_name(name)),
        _ => Err(EvalError::InvalidOperation(
            "expected type expression".to_string(),
        )),
    }
}

fn type_expr_from_name(name: &str) -> TypeExpr {
    match name {
        "Boolean"
        | "Integer"
        | "Real"
        | "String"
        | "UnlimitedNatural"
        | "OclAny"
        | "OclVoid"
        | "OclInvalid" => TypeExpr::Primitive(name.to_string()),
        _ => TypeExpr::Path(vec![name.to_string()]),
    }
}

fn select_by_kind<M: Metamodel>(
    env: &Environment<M>,
    source: &OclValue,
    target: &TypeExpr,
) -> Result<OclValue, EvalError> {
    if source.is_invalid() || matches!(source, OclValue::Null) {
        return Ok(OclValue::Invalid);
    }
    let elements = source.as_collection()?;
    let mut result = Vec::new();
    for elem in elements {
        if elem.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        if matches!(elem, OclValue::Null) {
            continue;
        }
        if is_kind_of(env, elem, target) {
            result.push(elem.clone());
        }
    }
    Ok(collection_from_source(source, result))
}

fn select_by_type<M: Metamodel>(
    env: &Environment<M>,
    source: &OclValue,
    target: &TypeExpr,
) -> Result<OclValue, EvalError> {
    if source.is_invalid() || matches!(source, OclValue::Null) {
        return Ok(OclValue::Invalid);
    }
    let elements = source.as_collection()?;
    let mut result = Vec::new();
    for elem in elements {
        if elem.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        if is_type_of(env, elem, target) {
            result.push(elem.clone());
        }
    }
    Ok(collection_from_source(source, result))
}

fn compare_values(left: &OclValue, right: &OclValue) -> Ordering {
    match (left, right) {
        (OclValue::Integer(a), OclValue::Integer(b)) => a.cmp(b),
        (OclValue::Real(a), OclValue::Real(b)) => a.partial_cmp(b).unwrap_or(Ordering::Equal),
        (OclValue::Integer(a), OclValue::Real(b)) => (*a as f64).partial_cmp(b).unwrap_or(Ordering::Equal),
        (OclValue::Real(a), OclValue::Integer(b)) => a.partial_cmp(&(*b as f64)).unwrap_or(Ordering::Equal),
        (OclValue::String(a), OclValue::String(b)) => a.cmp(b),
        _ => left.hash_key().cmp(&right.hash_key()),
    }
}
