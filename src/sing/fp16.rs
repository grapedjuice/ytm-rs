//! Sing's models in 16-bit floats: on a GPU they take half the memory of the 32-bit ones,
//! which an integrated GPU takes out of the computer's own. A model comes in 32-bit floats and
//! is rewritten in memory as the worker loads it.
//!
//! An ONNX file is a protobuf `ModelProto`. Only the weights, and the types of the graph's
//! input and output, are changed. Everything else is copied as it is.

use std::borrow::Cow;

use anyhow::{Context, bail, ensure};
use half::f16;

use crate::chromecast::{put_varint, varint};

/// `TensorProto.DataType`'s numbers.
const FLOAT: u64 = 1;
const FLOAT16: u64 = 10;

pub fn from_f32(model: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut found = false;
    let out = rewrite(model, |field, v| match (field, v) {
        (7, Value::Bytes(b)) => {
            found = true;
            graph(&b).map(Value::from)
        }
        (_, v) => Ok(v),
    })?;
    ensure!(found, "a model without a graph");
    Ok(out)
}

fn graph(msg: &[u8]) -> anyhow::Result<Vec<u8>> {
    rewrite(msg, |field, v| match (field, v) {
        (5, Value::Bytes(b)) => weights(&b).map(Value::from),
        // Its input, its output, and the types noted for what's in between.
        (11..=13, Value::Bytes(b)) => value_info(&b).map(Value::from),
        (_, v) => Ok(v),
    })
}

fn weights(msg: &[u8]) -> anyhow::Result<Vec<u8>> {
    let (mut float, mut converted) = (false, false);
    let out = rewrite(msg, |field, v| match (field, v) {
        (2, Value::Int(FLOAT)) => {
            float = true;
            Ok(Value::Int(FLOAT16))
        }
        (9, Value::Bytes(raw)) if float => {
            converted = true;
            halved(&raw).map(Value::from)
        }
        (_, v) => Ok(v),
    })?;
    ensure!(converted || !float, "weights not stored as raw bytes after their type");
    Ok(out)
}

fn halved(raw: &[u8]) -> anyhow::Result<Vec<u8>> {
    let (floats, rest) = raw.as_chunks::<4>();
    ensure!(rest.is_empty(), "weights of {} bytes", raw.len());
    let mut out = Vec::with_capacity(raw.len() / 2);
    for b in floats {
        let v = f32::from_le_bytes(*b);
        let h = f16::from_f32(v);
        ensure!(h.is_finite(), "a weight of {v}");
        out.extend_from_slice(&h.to_le_bytes());
    }
    Ok(out)
}

/// `ValueInfoProto.type.tensor_type.elem_type`.
fn value_info(msg: &[u8]) -> anyhow::Result<Vec<u8>> {
    rewrite(msg, |field, v| match (field, v) {
        (2, Value::Bytes(b)) => rewrite(&b, |field, v| match (field, v) {
            (1, Value::Bytes(b)) => rewrite(&b, |field, v| match (field, v) {
                (1, Value::Int(FLOAT)) => Ok(Value::Int(FLOAT16)),
                (_, v) => Ok(v),
            })
            .map(Value::from),
            (_, v) => Ok(v),
        })
        .map(Value::from),
        (_, v) => Ok(v),
    })
}

enum Value<'a> {
    Int(u64),
    Bytes(Cow<'a, [u8]>),
}

impl From<Vec<u8>> for Value<'_> {
    fn from(b: Vec<u8>) -> Self {
        Value::Bytes(b.into())
    }
}

/// Copy a message with each field's value as `change` gives it back.
fn rewrite<'a>(msg: &'a [u8], mut change: impl FnMut(u64, Value<'a>) -> anyhow::Result<Value<'a>>) -> anyhow::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(msg.len());
    let mut at = 0;
    while at < msg.len() {
        let key = varint(msg, &mut at)?;
        let value = match key & 7 {
            0 => Value::Int(varint(msg, &mut at)?),
            2 => {
                let len = usize::try_from(varint(msg, &mut at)?)?;
                let end = at.checked_add(len).filter(|&e| e <= msg.len()).context("a model cut short")?;
                let b = &msg[at..end];
                at = end;
                Value::Bytes(b.into())
            }
            wire => bail!("a field of wire type {wire}"),
        };
        put_varint(&mut out, key);
        match change(key >> 3, value)? {
            Value::Int(n) => put_varint(&mut out, n),
            Value::Bytes(b) => {
                put_varint(&mut out, b.len() as u64);
                out.extend_from_slice(&b);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(out: &mut Vec<u8>, field: u64, b: &[u8]) {
        put_varint(out, field << 3 | 2);
        put_varint(out, b.len() as u64);
        out.extend_from_slice(b);
    }

    fn int(out: &mut Vec<u8>, field: u64, n: u64) {
        put_varint(out, field << 3);
        put_varint(out, n);
    }

    fn msg(build: impl FnOnce(&mut Vec<u8>)) -> Vec<u8> {
        let mut out = Vec::new();
        build(&mut out);
        out
    }

    fn weights(name: &str, data_type: u64, raw: &[u8]) -> Vec<u8> {
        msg(|t| {
            int(t, 1, 2);
            int(t, 2, data_type);
            bytes(t, 8, name.as_bytes());
            bytes(t, 9, raw);
        })
    }

    fn raw(v: &[f32]) -> Vec<u8> {
        v.iter().flat_map(|v| v.to_le_bytes()).collect()
    }

    /// A graph's input or output of `elem_type`, with a shape after it.
    fn port(name: &str, elem_type: u64) -> Vec<u8> {
        let tensor = msg(|t| {
            int(t, 1, elem_type);
            bytes(t, 2, b"shape");
        });
        msg(|v| {
            bytes(v, 1, name.as_bytes());
            bytes(v, 2, &msg(|t| bytes(t, 1, &tensor)));
        })
    }

    fn model(input: &[u8], output: &[u8], tensors: &[Vec<u8>]) -> Vec<u8> {
        let graph = msg(|g| {
            bytes(g, 1, b"a node");
            bytes(g, 2, b"the graph's name");
            for t in tensors {
                bytes(g, 5, t);
            }
            bytes(g, 11, input);
            bytes(g, 12, output);
        });
        msg(|m| {
            int(m, 1, 6);
            bytes(m, 2, b"pytorch");
            bytes(m, 7, &graph);
            bytes(m, 8, b"opset");
        })
    }

    #[test]
    fn weights_input_and_output_become_16_bit_and_the_rest_stays() {
        let halves: Vec<u8> = [1.0f32, -2.5].iter().flat_map(|v| f16::from_f32(*v).to_le_bytes()).collect();
        let shape = 7i64.to_le_bytes();
        let from = model(&port("in", 1), &port("out", 1), &[weights("w", 1, &raw(&[1.0, -2.5])), weights("shape", 7, &shape)]);
        let to = model(&port("in", 10), &port("out", 10), &[weights("w", 10, &halves), weights("shape", 7, &shape)]);
        assert_eq!(from_f32(&from).unwrap(), to);
    }

    #[test]
    fn a_model_it_cant_convert_is_refused() {
        let (i, o) = (port("in", 1), port("out", 1));
        let good = model(&i, &o, &[weights("w", 1, &raw(&[1.0]))]);
        assert!(from_f32(&good).is_ok());
        // Cut short anywhere up to the end of its graph (the opset after it takes 7 bytes).
        for n in 0..good.len() - 7 {
            assert!(from_f32(&good[..n]).is_err(), "cut at {n}");
        }
        // A weight too large for 16 bits would turn into infinity.
        assert!(from_f32(&model(&i, &o, &[weights("w", 1, &raw(&[1e6]))])).is_err());
        // Weights that aren't whole floats, or aren't stored as raw bytes.
        assert!(from_f32(&model(&i, &o, &[weights("w", 1, &[0; 6])])).is_err());
        let typed = msg(|t| {
            int(t, 2, 1);
            bytes(t, 4, &raw(&[1.0]));
        });
        assert!(from_f32(&model(&i, &o, &[typed])).is_err());
        // Not a model at all.
        assert!(from_f32(b"<html>").is_err());
    }
}
