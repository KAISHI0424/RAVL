//! `volar sweep --parquet FILE` (T800, plan B5b) and `volar grid --parquet
//! FILE` (T1580): the CSV as one Parquet file, for tools that read columns
//! faster than text. A VOLAR addition.
//!
//! The file holds one row group with one column per CSV column, in the
//! CSV's order and under the CSV's names:
//!
//! - each parameter: `REQUIRED DOUBLE`;
//! - each output (and each sensitivity column): `OPTIONAL DOUBLE`, null in
//!   a row whose state failed;
//! - `error`: `OPTIONAL BYTE_ARRAY` (UTF-8 string), the failed state's
//!   message, null in a row that solved.
//!
//! A sensitivity without a value in a solved row is NaN (T2606), as an
//! undefined derivative is.
//!
//! The values are the numbers the CSV holds, read back from its text, so a
//! reader gets them bit for bit. Pages are written plain and
//! uncompressed (the crate is built without compression codecs), with no
//! dictionary.

use std::sync::Arc;

use parquet::basic::{Compression, LogicalType, Repetition, Type as PhysicalType};
use parquet::data_type::{ByteArray, ByteArrayType, DoubleType};
use parquet::file::properties::WriterProperties;
use parquet::file::writer::SerializedFileWriter;
use parquet::schema::types::Type;
use volar_aero::sweep::SweepFileTable;

/// The column that holds a failed state's message.
pub const ERROR_COLUMN: &str = "error";

/// The Parquet schema of `table`: its parameters (required), its outputs
/// (optional) and [`ERROR_COLUMN`], under the group name `sweep`.
///
/// # Errors
///
/// The parquet crate's message when a column name is refused.
pub fn schema(table: &SweepFileTable) -> Result<Type, String> {
    let double = |name: &str, rep: Repetition| {
        Type::primitive_type_builder(name, PhysicalType::DOUBLE)
            .with_repetition(rep)
            .build()
            .map(Arc::new)
            .map_err(|e| e.to_string())
    };
    let mut fields = Vec::new();
    for p in &table.parameters {
        fields.push(double(p, Repetition::REQUIRED)?);
    }
    for o in &table.outputs {
        fields.push(double(o, Repetition::OPTIONAL)?);
    }
    fields.push(Arc::new(
        Type::primitive_type_builder(ERROR_COLUMN, PhysicalType::BYTE_ARRAY)
            .with_repetition(Repetition::OPTIONAL)
            .with_logical_type(Some(LogicalType::String))
            .build()
            .map_err(|e| e.to_string())?,
    ));
    Type::group_type_builder("sweep")
        .with_fields(fields)
        .build()
        .map_err(|e| e.to_string())
}

/// `table` as the bytes of a Parquet file (see the module text).
///
/// # Errors
///
/// The parquet crate's message when it refuses the schema or a column.
pub fn to_parquet(table: &SweepFileTable) -> Result<Vec<u8>, String> {
    let err = |e: parquet::errors::ParquetError| e.to_string();
    let props = WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED)
        .set_dictionary_enabled(false)
        .set_created_by(format!("volar {}", env!("CARGO_PKG_VERSION")))
        .build();
    let mut out = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut out, Arc::new(schema(table)?), Arc::new(props))
        .map_err(err)?;
    let mut group = writer.next_row_group().map_err(err)?;
    for k in 0..table.parameters.len() {
        let values: Vec<f64> = table.rows.iter().map(|r| r.values[k]).collect();
        let mut col = group.next_column().map_err(err)?.ok_or("missing column")?;
        col.typed::<DoubleType>()
            .write_batch(&values, None, None)
            .map_err(err)?;
        col.close().map_err(err)?;
    }
    for k in 0..table.outputs.len() {
        let values: Vec<f64> = table
            .rows
            .iter()
            .filter_map(|r| r.result.as_ref().ok().map(|v| v[k]))
            .collect();
        let levels: Vec<i16> = table
            .rows
            .iter()
            .map(|r| i16::from(r.result.is_ok()))
            .collect();
        let mut col = group.next_column().map_err(err)?.ok_or("missing column")?;
        col.typed::<DoubleType>()
            .write_batch(&values, Some(&levels), None)
            .map_err(err)?;
        col.close().map_err(err)?;
    }
    let messages: Vec<ByteArray> = table
        .rows
        .iter()
        .filter_map(|r| r.result.as_ref().err())
        .map(|m| ByteArray::from(m.as_str()))
        .collect();
    let levels: Vec<i16> = table
        .rows
        .iter()
        .map(|r| i16::from(r.result.is_err()))
        .collect();
    let mut col = group.next_column().map_err(err)?.ok_or("missing column")?;
    col.typed::<ByteArrayType>()
        .write_batch(&messages, Some(&levels), None)
        .map_err(err)?;
    col.close().map_err(err)?;
    group.close().map_err(err)?;
    writer.close().map_err(err)?;
    Ok(out)
}
