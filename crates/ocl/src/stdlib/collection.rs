use std::collections::HashMap;

use crate::error::EvalError;
use crate::types::OclValue;

impl OclValue {
    pub fn size(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::Set(v)
            | OclValue::OrderedSet(v)
            | OclValue::Bag(v)
            | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                Ok(OclValue::Integer(v.len() as i64))
            }
            OclValue::String(s) => Ok(OclValue::Integer(s.chars().count() as i64)),
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    pub fn is_empty(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::Set(v)
            | OclValue::OrderedSet(v)
            | OclValue::Bag(v)
            | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                Ok(OclValue::Boolean(v.is_empty()))
            }
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    pub fn not_empty(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::Set(v)
            | OclValue::OrderedSet(v)
            | OclValue::Bag(v)
            | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                Ok(OclValue::Boolean(!v.is_empty()))
            }
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    pub fn includes(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::Boolean(
            collection
                .iter()
                .any(|e| e.ocl_equals(element).as_bool() == Some(true)),
        ))
    }

    pub fn excludes(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        let result = self.includes(element)?;
        match result {
            OclValue::Boolean(value) => Ok(OclValue::Boolean(!value)),
            OclValue::Invalid => Ok(OclValue::Invalid),
            OclValue::Null => Ok(OclValue::Null),
            other => Err(EvalError::type_mismatch("Boolean", other.type_name())),
        }
    }

    pub fn includes_all(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let other_values = other.as_collection()?;
        if contains_invalid(other_values) {
            return Ok(OclValue::Invalid);
        }
        let result = other_values
            .iter()
            .all(|item| collection.iter().any(|e| e.ocl_equals(item).as_bool() == Some(true)));
        Ok(OclValue::Boolean(result))
    }

    pub fn excludes_all(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let other_values = other.as_collection()?;
        if contains_invalid(other_values) {
            return Ok(OclValue::Invalid);
        }
        let result = other_values
            .iter()
            .all(|item| collection.iter().all(|e| e.ocl_equals(item).as_bool() != Some(true)));
        Ok(OclValue::Boolean(result))
    }

    pub fn count(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let count = collection
            .iter()
            .filter(|e| e.ocl_equals(element).as_bool() == Some(true))
            .count();
        Ok(OclValue::Integer(count as i64))
    }

    pub fn first(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(v) | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                if v.is_empty() {
                    return Ok(OclValue::Invalid);
                }
                Ok(v.first().cloned().unwrap_or(OclValue::Invalid))
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn last(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(v) | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                if v.is_empty() {
                    return Ok(OclValue::Invalid);
                }
                Ok(v.last().cloned().unwrap_or(OclValue::Invalid))
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn at(&self, index: i64) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(v) | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                if index <= 0 || index as usize > v.len() {
                    return Ok(OclValue::Invalid);
                }
                let idx = (index - 1) as usize;
                Ok(v.get(idx).cloned().unwrap_or(OclValue::Invalid))
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn index_of(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        match self {
            OclValue::OrderedSet(v) | OclValue::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(OclValue::Invalid);
                }
                for (idx, item) in v.iter().enumerate() {
                    if item.ocl_equals(element).as_bool() == Some(true) {
                        return Ok(OclValue::Integer((idx + 1) as i64));
                    }
                }
                Ok(OclValue::Invalid)
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn union(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(OclValue::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(OclValue::Invalid);
        }

        let result_kind = if matches!(self, OclValue::Sequence(_))
            && matches!(other, OclValue::Sequence(_))
        {
            "Sequence"
        } else if matches!(self, OclValue::Bag(_)) || matches!(other, OclValue::Bag(_)) {
            "Bag"
        } else if matches!(self, OclValue::OrderedSet(_)) {
            "OrderedSet"
        } else {
            "Set"
        };

        let mut result: Vec<OclValue> = self_elems.to_vec();
        match result_kind {
            "Set" | "OrderedSet" => {
                for elem in other_elems {
                    if !result.iter().any(|e| e.ocl_equals(elem).as_bool() == Some(true)) {
                        result.push(elem.clone());
                    }
                }
            }
            _ => result.extend_from_slice(other_elems),
        }

        let value = match result_kind {
            "Sequence" => OclValue::Sequence(result),
            "Bag" => OclValue::Bag(result),
            "OrderedSet" => OclValue::OrderedSet(result),
            _ => OclValue::Set(result),
        };
        Ok(value)
    }

    pub fn intersection(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(OclValue::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(OclValue::Invalid);
        }
        let self_unique = matches!(self, OclValue::Set(_) | OclValue::OrderedSet(_));
        let other_unique = matches!(other, OclValue::Set(_) | OclValue::OrderedSet(_));

        if self_unique || other_unique {
            let mut result: Vec<OclValue> = Vec::new();
            for elem in self_elems {
                if other_elems
                    .iter()
                    .any(|o| o.ocl_equals(elem).as_bool() == Some(true))
                    && !result
                        .iter()
                        .any(|r| r.ocl_equals(elem).as_bool() == Some(true))
                {
                    result.push(elem.clone());
                }
            }
            if matches!(self, OclValue::OrderedSet(_)) {
                Ok(OclValue::OrderedSet(result))
            } else {
                Ok(OclValue::Set(result))
            }
        } else {
            let mut other_counts: HashMap<String, usize> = HashMap::new();
            for elem in other_elems {
                *other_counts.entry(elem.hash_key()).or_insert(0) += 1;
            }
            let mut used: HashMap<String, usize> = HashMap::new();
            let mut result = Vec::new();
            for elem in self_elems {
                let key = elem.hash_key();
                let max = other_counts.get(&key).copied().unwrap_or(0);
                let count = used.get(&key).copied().unwrap_or(0);
                if count < max {
                    result.push(elem.clone());
                    used.insert(key, count + 1);
                }
            }
            Ok(OclValue::Bag(result))
        }
    }

    pub fn including(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let mut result = self.as_collection()?.to_vec();
        if contains_invalid(&result) {
            return Ok(OclValue::Invalid);
        }
        match self {
            OclValue::Set(_) | OclValue::OrderedSet(_) => {
                if !result.iter().any(|e| e.ocl_equals(element).as_bool() == Some(true)) {
                    result.push(element.clone());
                }
            }
            _ => result.push(element.clone()),
        }
        Ok(self.with_elements(result))
    }

    pub fn excluding(&self, element: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let result: Vec<_> = collection
            .iter()
            .filter(|e| e.ocl_equals(element).as_bool() != Some(true))
            .cloned()
            .collect();
        Ok(self.with_elements(result))
    }

    pub fn symmetric_difference(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(OclValue::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(OclValue::Invalid);
        }
        let mut result = Vec::new();

        for elem in self_elems {
            if !other_elems.iter().any(|o| o.ocl_equals(elem).as_bool() == Some(true)) {
                result.push(elem.clone());
            }
        }

        for elem in other_elems {
            if !self_elems.iter().any(|o| o.ocl_equals(elem).as_bool() == Some(true)) {
                result.push(elem.clone());
            }
        }

        Ok(self.with_elements(result))
    }

    pub fn as_set(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let mut seen = Vec::new();
        let mut result = Vec::new();
        for item in collection {
            if !seen.iter().any(|e: &OclValue| e.ocl_equals(item).as_bool() == Some(true)) {
                seen.push(item.clone());
                result.push(item.clone());
            }
        }
        Ok(OclValue::Set(result))
    }

    pub fn as_ordered_set(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let mut seen = Vec::new();
        let mut result = Vec::new();
        for item in collection {
            if !seen.iter().any(|e: &OclValue| e.ocl_equals(item).as_bool() == Some(true)) {
                seen.push(item.clone());
                result.push(item.clone());
            }
        }
        Ok(OclValue::OrderedSet(result))
    }

    pub fn as_bag(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::Bag(collection.to_vec()))
    }

    pub fn as_sequence(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        Ok(OclValue::Sequence(collection.to_vec()))
    }

    pub fn flatten(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(OclValue::Invalid);
        }
        let mut result = Vec::new();
        for elem in collection {
            if elem.is_invalid() {
                return Ok(OclValue::Invalid);
            }
            if elem.is_collection() {
                let nested = elem.as_collection()?;
                if contains_invalid(nested) {
                    return Ok(OclValue::Invalid);
                }
                result.extend_from_slice(nested);
            } else {
                result.push(elem.clone());
            }
        }
        Ok(self.with_elements(result))
    }

    pub fn reverse(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(_) | OclValue::Sequence(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(OclValue::Invalid);
                }
                let mut values = values.to_vec();
                values.reverse();
                Ok(self.with_elements(values))
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn append(&self, value: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(OclValue::Invalid);
        }
        let mut values = values.to_vec();
        values.push(value.clone());
        Ok(self.with_elements(values))
    }

    pub fn prepend(&self, value: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(OclValue::Invalid);
        }
        let mut values = values.to_vec();
        values.insert(0, value.clone());
        Ok(self.with_elements(values))
    }

    pub fn insert_at(&self, index: i64, value: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(OclValue::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(OclValue::Invalid);
        }
        let len = values.len() as i64;
        if index <= 0 || index > len + 1 {
            return Ok(OclValue::Invalid);
        }
        let mut values = values.to_vec();
        let idx = (index - 1) as usize;
        if idx >= values.len() {
            values.push(value.clone());
        } else {
            values.insert(idx, value.clone());
        }
        Ok(self.with_elements(values))
    }

    pub fn sub_sequence(&self, start: i64, end: i64) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(_) | OclValue::Sequence(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(OclValue::Invalid);
                }
                let len = values.len() as i64;
                if start <= 0 || end <= 0 || start > end || end > len {
                    return Ok(OclValue::Invalid);
                }
                let start_idx = (start - 1) as usize;
                let end_idx = (end - 1) as usize;
                let slice = values
                    .iter()
                    .skip(start_idx)
                    .take(end_idx - start_idx + 1)
                    .cloned()
                    .collect();
                Ok(self.with_elements(slice))
            }
            _ => Err(EvalError::type_mismatch("OrderedCollection", self.type_name())),
        }
    }

    pub fn sub_ordered_set(&self, start: i64, end: i64) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            OclValue::OrderedSet(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(OclValue::Invalid);
                }
                let len = values.len() as i64;
                if start <= 0 || end <= 0 || start > end || end > len {
                    return Ok(OclValue::Invalid);
                }
                let start_idx = (start - 1) as usize;
                let end_idx = (end - 1) as usize;
                let slice = values
                    .iter()
                    .skip(start_idx)
                    .take(end_idx - start_idx + 1)
                    .cloned()
                    .collect();
                Ok(OclValue::OrderedSet(slice))
            }
            _ => Err(EvalError::type_mismatch("OrderedSet", self.type_name())),
        }
    }

    pub fn sum(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut total = 0.0f64;
        let mut all_integer = true;
        for value in self.as_collection()? {
            match value {
                OclValue::Integer(v) => total += *v as f64,
                OclValue::Real(v) => {
                    total += *v;
                    all_integer = false;
                }
                OclValue::Null | OclValue::Invalid => return Ok(OclValue::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            }
        }
        if all_integer {
            Ok(OclValue::Integer(total as i64))
        } else {
            Ok(OclValue::Real(total))
        }
    }

    pub fn product(&self, other: &OclValue) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let left = self.as_collection()?;
        let right = other.as_collection()?;
        if contains_invalid(left) || contains_invalid(right) {
            return Ok(OclValue::Invalid);
        }
        let mut tuples = Vec::new();
        for l in left {
            for r in right {
                let mut values = HashMap::new();
                values.insert("first".to_string(), l.clone());
                values.insert("second".to_string(), r.clone());
                tuples.push(OclValue::Tuple(values));
            }
        }
        Ok(OclValue::Set(tuples))
    }

    pub fn min(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut min_value: Option<f64> = None;
        let mut all_integer = true;
        for value in self.as_collection()? {
            let value = match value {
                OclValue::Integer(v) => *v as f64,
                OclValue::Real(v) => {
                    all_integer = false;
                    *v
                }
                OclValue::Null | OclValue::Invalid => return Ok(OclValue::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            };
            min_value = Some(match min_value {
                Some(current) => current.min(value),
                None => value,
            });
        }
        let min_value = match min_value {
            Some(value) => value,
            None => return Ok(OclValue::Invalid),
        };
        if all_integer {
            Ok(OclValue::Integer(min_value as i64))
        } else {
            Ok(OclValue::Real(min_value))
        }
    }

    pub fn max(&self) -> Result<OclValue, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut max_value: Option<f64> = None;
        let mut all_integer = true;
        for value in self.as_collection()? {
            let value = match value {
                OclValue::Integer(v) => *v as f64,
                OclValue::Real(v) => {
                    all_integer = false;
                    *v
                }
                OclValue::Null | OclValue::Invalid => return Ok(OclValue::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            };
            max_value = Some(match max_value {
                Some(current) => current.max(value),
                None => value,
            });
        }
        let max_value = match max_value {
            Some(value) => value,
            None => return Ok(OclValue::Invalid),
        };
        if all_integer {
            Ok(OclValue::Integer(max_value as i64))
        } else {
            Ok(OclValue::Real(max_value))
        }
    }
}

fn undefined_result(value: &OclValue) -> Option<OclValue> {
    match value {
        OclValue::Invalid => Some(OclValue::Invalid),
        OclValue::Null => Some(OclValue::Null),
        _ => None,
    }
}

fn contains_invalid(values: &[OclValue]) -> bool {
    values.iter().any(|value| value.is_invalid())
}
