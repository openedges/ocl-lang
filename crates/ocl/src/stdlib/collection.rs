// Copyright (c) 2026 Contributors to the ocl-lang project
//
// This program and the accompanying materials are made available under the
// terms of the Eclipse Public License v. 2.0 which is available at
// http://www.eclipse.org/legal/epl-2.0.
//
// SPDX-License-Identifier: EPL-2.0

#![allow(clippy::cast_precision_loss)]
//! Collection helper operations for `OclValue`.
//!
//! ```rust
//! use ocl::OclValue;
//!
//! let value = OclValue::Sequence(vec![OclValue::Integer(1), OclValue::Integer(2)]);
//! let size = value.size().unwrap();
//! assert!(matches!(size, OclValue::Integer(2)));
//! ```

use std::collections::HashMap;

use crate::error::EvalError;
use crate::types::OclValue;

impl OclValue {
    /// Return the size of a collection or the length of a string.
    ///
    /// ```rust
    /// use ocl::OclValue;
    ///
    /// let value = OclValue::Sequence(vec![OclValue::Integer(1), OclValue::Integer(2)]);
    /// let size = value.size().unwrap();
    /// assert!(matches!(size, OclValue::Integer(2)));
    /// ```
    pub fn size(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::Set(v) | Self::OrderedSet(v) | Self::Bag(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                Ok(Self::Integer(v.len() as i64))
            }
            Self::String(s) => Ok(Self::Integer(s.chars().count() as i64)),
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    /// Return true if the collection is empty.
    pub fn is_empty(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::Set(v) | Self::OrderedSet(v) | Self::Bag(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                Ok(Self::Boolean(v.is_empty()))
            }
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    /// Return true if the collection is not empty.
    pub fn not_empty(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::Set(v) | Self::OrderedSet(v) | Self::Bag(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                Ok(Self::Boolean(!v.is_empty()))
            }
            _ => Err(EvalError::type_mismatch("Collection", self.type_name())),
        }
    }

    /// Return true if the collection includes the provided element.
    ///
    /// ```rust
    /// use ocl::OclValue;
    ///
    /// let value = OclValue::Set(vec![OclValue::Integer(1)]);
    /// let result = value.includes(&OclValue::Integer(1)).unwrap();
    /// assert!(matches!(result, OclValue::Boolean(true)));
    /// ```
    pub fn includes(&self, element: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(Self::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        Ok(Self::Boolean(collection.iter().any(|e| e == element)))
    }

    /// Return true if the collection excludes the provided element.
    pub fn excludes(&self, element: &Self) -> Result<Self, EvalError> {
        let result = self.includes(element)?;
        match result {
            Self::Boolean(value) => Ok(Self::Boolean(!value)),
            Self::Invalid => Ok(Self::Invalid),
            Self::Null => Ok(Self::Null),
            other => Err(EvalError::type_mismatch("Boolean", other.type_name())),
        }
    }

    /// Return true if the collection includes all elements in `other`.
    pub fn includes_all(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let other_values = other.as_collection()?;
        if contains_invalid(other_values) {
            return Ok(Self::Invalid);
        }
        let result = other_values
            .iter()
            .all(|item| collection.iter().any(|e| e == item));
        Ok(Self::Boolean(result))
    }

    /// Return true if the collection excludes all elements in `other`.
    pub fn excludes_all(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let other_values = other.as_collection()?;
        if contains_invalid(other_values) {
            return Ok(Self::Invalid);
        }
        let result = other_values
            .iter()
            .all(|item| collection.iter().all(|e| e != item));
        Ok(Self::Boolean(result))
    }

    /// Count occurrences of the provided element.
    pub fn count(&self, element: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(Self::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let count = collection
            .iter()
            .filter(|e| e.ocl_equals(element).as_bool() == Some(true))
            .count();
        Ok(Self::Integer(count as i64))
    }

    /// Return the first element of an ordered collection.
    pub fn first(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                if v.is_empty() {
                    return Ok(Self::Invalid);
                }
                Ok(v.first().cloned().unwrap_or(Self::Invalid))
            }
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Return the last element of an ordered collection.
    pub fn last(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                if v.is_empty() {
                    return Ok(Self::Invalid);
                }
                Ok(v.last().cloned().unwrap_or(Self::Invalid))
            }
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Return the element at the given 1-based index.
    pub fn at(&self, index: i64) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                if index <= 0 || index as usize > v.len() {
                    return Ok(Self::Invalid);
                }
                let idx = (index - 1) as usize;
                Ok(v.get(idx).cloned().unwrap_or(Self::Invalid))
            }
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Return the 1-based index of the provided element.
    pub fn index_of(&self, element: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(Self::Invalid);
        }
        match self {
            Self::OrderedSet(v) | Self::Sequence(v) => {
                if contains_invalid(v) {
                    return Ok(Self::Invalid);
                }
                for (idx, item) in v.iter().enumerate() {
                    if item == element {
                        return Ok(Self::Integer((idx + 1) as i64));
                    }
                }
                Ok(Self::Invalid)
            }
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Return the union of this collection with `other`.
    pub fn union(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(Self::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(Self::Invalid);
        }

        let result_kind = if matches!(self, Self::Sequence(_)) && matches!(other, Self::Sequence(_))
        {
            "Sequence"
        } else if matches!(self, Self::Bag(_)) || matches!(other, Self::Bag(_)) {
            "Bag"
        } else if matches!(self, Self::OrderedSet(_)) {
            "OrderedSet"
        } else {
            "Set"
        };

        let mut result: Vec<Self> = self_elems.to_vec();
        match result_kind {
            "Set" | "OrderedSet" => {
                for elem in other_elems {
                    if !result.iter().any(|e| e == elem) {
                        result.push(elem.clone());
                    }
                }
            }
            _ => result.extend_from_slice(other_elems),
        }

        let value = match result_kind {
            "Sequence" => Self::Sequence(result),
            "Bag" => Self::Bag(result),
            "OrderedSet" => Self::OrderedSet(result),
            _ => Self::Set(result),
        };
        Ok(value)
    }

    /// Return the intersection of this collection with `other`.
    pub fn intersection(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(Self::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(Self::Invalid);
        }
        let self_unique = matches!(self, Self::Set(_) | Self::OrderedSet(_));
        let other_unique = matches!(other, Self::Set(_) | Self::OrderedSet(_));

        if self_unique || other_unique {
            let mut result: Vec<Self> = Vec::new();
            for elem in self_elems {
                if other_elems.iter().any(|o| o == elem) && !result.iter().any(|r| r == elem) {
                    result.push(elem.clone());
                }
            }
            if matches!(self, Self::OrderedSet(_)) {
                Ok(Self::OrderedSet(result))
            } else {
                Ok(Self::Set(result))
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
            Ok(Self::Bag(result))
        }
    }

    /// Return a collection with `element` included.
    pub fn including(&self, element: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(Self::Invalid);
        }
        let mut result = self.as_collection()?.to_vec();
        if contains_invalid(&result) {
            return Ok(Self::Invalid);
        }
        match self {
            Self::Set(_) | Self::OrderedSet(_) => {
                if !result.iter().any(|e| e == element) {
                    result.push(element.clone());
                }
            }
            _ => result.push(element.clone()),
        }
        Ok(self.with_elements(result))
    }

    /// Return a collection with `element` excluded.
    pub fn excluding(&self, element: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if element.is_invalid() {
            return Ok(Self::Invalid);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let result: Vec<_> = collection
            .iter()
            .filter(|e| *e != element)
            .cloned()
            .collect();
        Ok(self.with_elements(result))
    }

    /// Return the symmetric difference with `other`.
    pub fn symmetric_difference(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let self_elems = self.as_collection()?;
        if contains_invalid(self_elems) {
            return Ok(Self::Invalid);
        }
        let other_elems = other.as_collection()?;
        if contains_invalid(other_elems) {
            return Ok(Self::Invalid);
        }
        let mut result = Vec::new();

        for elem in self_elems {
            if !other_elems.iter().any(|o| o == elem) {
                result.push(elem.clone());
            }
        }

        for elem in other_elems {
            if !self_elems.iter().any(|o| o == elem) {
                result.push(elem.clone());
            }
        }

        Ok(self.with_elements(result))
    }

    /// Convert the collection to a Set.
    pub fn as_set(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let mut seen = Vec::new();
        let mut result = Vec::new();
        for item in collection {
            if !seen.iter().any(|e: &Self| e == item) {
                seen.push(item.clone());
                result.push(item.clone());
            }
        }
        Ok(Self::Set(result))
    }

    /// Convert the collection to an `OrderedSet`.
    pub fn as_ordered_set(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let mut seen = Vec::new();
        let mut result = Vec::new();
        for item in collection {
            if !seen.iter().any(|e: &Self| e == item) {
                seen.push(item.clone());
                result.push(item.clone());
            }
        }
        Ok(Self::OrderedSet(result))
    }

    /// Convert the collection to a Bag.
    pub fn as_bag(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        Ok(Self::Bag(collection.to_vec()))
    }

    /// Convert the collection to a Sequence.
    pub fn as_sequence(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        Ok(Self::Sequence(collection.to_vec()))
    }

    /// Flatten nested collections.
    pub fn flatten(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let collection = self.as_collection()?;
        if contains_invalid(collection) {
            return Ok(Self::Invalid);
        }
        let mut result = Vec::new();
        for elem in collection {
            if elem.is_invalid() {
                return Ok(Self::Invalid);
            }
            if elem.is_collection() {
                let nested = elem.as_collection()?;
                if contains_invalid(nested) {
                    return Ok(Self::Invalid);
                }
                result.extend_from_slice(nested);
            } else {
                result.push(elem.clone());
            }
        }
        match self {
            Self::Set(_) => Ok(Self::Set(unique_values(result))),
            Self::OrderedSet(_) => Ok(Self::OrderedSet(unique_values(result))),
            _ => Ok(self.with_elements(result)),
        }
    }

    /// Reverse an ordered collection.
    pub fn reverse(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(_) | Self::Sequence(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(Self::Invalid);
                }
                let mut values = values.to_vec();
                values.reverse();
                Ok(self.with_elements(values))
            }
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Append a value to an ordered collection.
    pub fn append(&self, value: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(Self::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(Self::Invalid);
        }
        let mut values = values.to_vec();
        values.push(value.clone());
        Ok(self.with_elements(values))
    }

    /// Prepend a value to an ordered collection.
    pub fn prepend(&self, value: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(Self::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(Self::Invalid);
        }
        let mut values = values.to_vec();
        values.insert(0, value.clone());
        Ok(self.with_elements(values))
    }

    /// Insert a value at the given 1-based index.
    pub fn insert_at(&self, index: i64, value: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if value.is_invalid() {
            return Ok(Self::Invalid);
        }
        let values = self.as_collection()?;
        if contains_invalid(values) {
            return Ok(Self::Invalid);
        }
        let len = values.len() as i64;
        if index <= 0 || index > len + 1 {
            return Ok(Self::Invalid);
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

    /// Return a subsequence from `start` to `end` (1-based, inclusive).
    pub fn sub_sequence(&self, start: i64, end: i64) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(_) | Self::Sequence(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(Self::Invalid);
                }
                let len = values.len() as i64;
                if start <= 0 || end <= 0 || start > end || end > len {
                    return Ok(Self::Invalid);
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
            _ => Err(EvalError::type_mismatch(
                "OrderedCollection",
                self.type_name(),
            )),
        }
    }

    /// Return an ordered set slice from `start` to `end` (1-based, inclusive).
    pub fn sub_ordered_set(&self, start: i64, end: i64) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        match self {
            Self::OrderedSet(_) => {
                let values = self.as_collection()?;
                if contains_invalid(values) {
                    return Ok(Self::Invalid);
                }
                let len = values.len() as i64;
                if start <= 0 || end <= 0 || start > end || end > len {
                    return Ok(Self::Invalid);
                }
                let start_idx = (start - 1) as usize;
                let end_idx = (end - 1) as usize;
                let slice = values
                    .iter()
                    .skip(start_idx)
                    .take(end_idx - start_idx + 1)
                    .cloned()
                    .collect();
                Ok(Self::OrderedSet(slice))
            }
            _ => Err(EvalError::type_mismatch("OrderedSet", self.type_name())),
        }
    }

    /// Sum numeric elements in the collection.
    pub fn sum(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut total = 0.0f64;
        let mut all_integer = true;
        for value in self.as_collection()? {
            match value {
                Self::Integer(v) => total += *v as f64,
                Self::Real(v) => {
                    total += *v;
                    all_integer = false;
                }
                Self::Null | Self::Invalid => return Ok(Self::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            }
        }
        if all_integer {
            Ok(Self::Integer(total as i64))
        } else {
            Ok(Self::Real(total))
        }
    }

    /// Return the cartesian product with `other`.
    pub fn product(&self, other: &Self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        if let Some(undefined) = undefined_result(other) {
            return Ok(undefined);
        }
        let left = self.as_collection()?;
        let right = other.as_collection()?;
        if contains_invalid(left) || contains_invalid(right) {
            return Ok(Self::Invalid);
        }
        let mut tuples = Vec::new();
        for l in left {
            for r in right {
                let mut values = HashMap::new();
                values.insert("first".to_string(), l.clone());
                values.insert("second".to_string(), r.clone());
                tuples.push(Self::Tuple(values));
            }
        }
        Ok(Self::Set(tuples))
    }

    /// Return the minimum element in the collection.
    pub fn min(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut min_value: Option<f64> = None;
        let mut all_integer = true;
        for value in self.as_collection()? {
            let value = match value {
                Self::Integer(v) => *v as f64,
                Self::Real(v) => {
                    all_integer = false;
                    *v
                }
                Self::Null | Self::Invalid => return Ok(Self::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            };
            min_value = Some(match min_value {
                Some(current) => current.min(value),
                None => value,
            });
        }
        let Some(min_value) = min_value else {
            return Ok(Self::Invalid);
        };
        if all_integer {
            Ok(Self::Integer(min_value as i64))
        } else {
            Ok(Self::Real(min_value))
        }
    }

    /// Return the maximum element in the collection.
    pub fn max(&self) -> Result<Self, EvalError> {
        if let Some(undefined) = undefined_result(self) {
            return Ok(undefined);
        }
        let mut max_value: Option<f64> = None;
        let mut all_integer = true;
        for value in self.as_collection()? {
            let value = match value {
                Self::Integer(v) => *v as f64,
                Self::Real(v) => {
                    all_integer = false;
                    *v
                }
                Self::Null | Self::Invalid => return Ok(Self::Invalid),
                _ => return Err(EvalError::type_mismatch("Number", value.type_name())),
            };
            max_value = Some(match max_value {
                Some(current) => current.max(value),
                None => value,
            });
        }
        let Some(max_value) = max_value else {
            return Ok(Self::Invalid);
        };
        if all_integer {
            Ok(Self::Integer(max_value as i64))
        } else {
            Ok(Self::Real(max_value))
        }
    }
}

const fn undefined_result(value: &OclValue) -> Option<OclValue> {
    match value {
        OclValue::Invalid => Some(OclValue::Invalid),
        OclValue::Null => Some(OclValue::Null),
        _ => None,
    }
}

fn contains_invalid(values: &[OclValue]) -> bool {
    values.iter().any(super::super::types::OclValue::is_invalid)
}

fn unique_values(values: Vec<OclValue>) -> Vec<OclValue> {
    let mut seen = Vec::new();
    let mut result = Vec::new();
    for item in values {
        if !seen.iter().any(|e: &OclValue| e == &item) {
            seen.push(item.clone());
            result.push(item);
        }
    }
    result
}