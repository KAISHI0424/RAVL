//! `volar sweep --parquet FILE` (T800, plan B5b), `volar grid --parquet
//! FILE` (T1580) and `volar polars --parquet FILE` (T2614,
//! [`strip_polars_to_parquet`]): the CSV as one Parquet file, for tools
//! that read columns faster than text. A VOLAR addition.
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
//! The strip polars' columns are `strip` (`REQUIRED INT32`) and `OPTIONAL
//! DOUBLE` for every other, null where the CSV's cell is empty (the table's
//! columns in a strip without a section polar).
//!
//! The values are the numbers the CSV holds, read back from its text, so a
//! reader gets them bit for bit. Pages are written plain and
//! uncompressed (the crate is built without compression codecs), with no
//! dictionary.

use std::sync::Arc;

use parquet::basic::{Compression, LogicalType, Repetition, Type as PhysicalType};
use parquet::data_type::{ByteArray, ByteArrayType, DoubleType, Int32Type};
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

/// How every file is written: plain, uncompressed, no dictionary.
fn properties() -> WriterProperties {
    WriterProperties::builder()
        .set_compression(Compression::UNCOMPRESSED)
        .set_dictionary_enabled(false)
        .set_created_by(format!("volar {}", env!("CARGO_PKG_VERSION")))
        .build()
}

/// `volar polars`' CSV (`volar_aero::polar::STRIP_POLARS_HEADER`'s columns,
/// with `--critical-mach` also its own) as the bytes of a Parquet file (see
/// the module text), under the group name `polars`.
///
/// # Errors
///
/// A cell that is no number, a row with another number of cells than the
/// header, and the parquet crate's message when it refuses a column.
pub fn strip_polars_to_parquet(csv: &str) -> Result<Vec<u8>, String> {
    let err = |e: parquet::errors::ParquetError| e.to_string();
    let mut lines = csv.lines();
    let names: Vec<&str> = lines.next().unwrap_or_default().split(',').collect();
    let mut strips: Vec<i32> = Vec::new();
    // Each other column's cells, `None` for an empty one.
    let mut columns: Vec<Vec<Option<f64>>> = vec![Vec::new(); names.len() - 1];
    for (k, line) in lines.enumerate() {
        let cells: Vec<&str> = line.split(',').collect();
        let line = k + 2;
        if cells.len() != names.len() {
            return Err(format!(
                "line {line}: {} cells for {} columns",
                cells.len(),
                names.len()
            ));
        }
        let wrong = |cell: &str| format!("line {line}: `{cell}` is not a number");
        strips.push(cells[0].parse().map_err(|_| wrong(cells[0]))?);
        for (column, cell) in columns.iter_mut().zip(&cells[1..]) {
            column.push(match *cell {
                "" => None,
                c => Some(c.parse().map_err(|_| wrong(c))?),
            });
        }
    }
    let field = |name: &str, kind: PhysicalType, rep: Repetition| {
        Type::primitive_type_builder(name, kind)
            .with_repetition(rep)
            .build()
            .map(Arc::new)
            .map_err(err)
    };
    let mut fields = vec![field(names[0], PhysicalType::INT32, Repetition::REQUIRED)?];
    for name in &names[1..] {
        fields.push(field(name, PhysicalType::DOUBLE, Repetition::OPTIONAL)?);
    }
    let schema = Type::group_type_builder("polars")
        .with_fields(fields)
        .build()
        .map_err(err)?;
    let mut out = Vec::new();
    let mut writer = SerializedFileWriter::new(&mut out, Arc::new(schema), Arc::new(properties()))
        .map_err(err)?;
    let mut group = writer.next_row_group().map_err(err)?;
    let mut col = group.next_column().map_err(err)?.ok_or("missing column")?;
    col.typed::<Int32Type>()
        .write_batch(&strips, None, None)
        .map_err(err)?;
    col.close().map_err(err)?;
    for column in &columns {
        let values: Vec<f64> = column.iter().copied().flatten().collect();
        let levels: Vec<i16> = column.iter().map(|c| i16::from(c.is_some())).collect();
        let mut col = group.next_column().map_err(err)?.ok_or("missing column")?;
        col.typed::<DoubleType>()
            .write_batch(&values, Some(&levels), None)
            .map_err(err)?;
        col.close().map_err(err)?;
    }
    group.close().map_err(err)?;
    writer.close().map_err(err)?;
    Ok(out)
}

/// `table` as the bytes of a Parquet file (see the module text).
///
/// # Errors
///
/// The parquet crate's message when it refuses the schema or a column.
pub fn to_parquet(table: &SweepFileTable) -> Result<Vec<u8>, String> {
    let err = |e: parquet::errors::ParquetError| e.to_string();
    let props = properties();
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
