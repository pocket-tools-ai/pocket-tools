use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

/// Whether the processors have judged an operation. `Valid` and `Rejected`
/// are final.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Received,
    Valid,
    Rejected,
}

impl Status {
    pub fn is_final(self) -> bool {
        matches!(self, Status::Valid | Status::Rejected)
    }
}

#[derive(thiserror::Error, Debug)]
#[error("{0} is not a status this database writes")]
struct NotAStatus(String);

impl ToSql for Status {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(match self {
            Status::Received => "received",
            Status::Valid => "valid",
            Status::Rejected => "rejected",
        }))
    }
}

impl FromSql for Status {
    fn column_result(value: ValueRef<'_>) -> FromSqlResult<Self> {
        match value.as_str()? {
            "received" => Ok(Status::Received),
            "valid" => Ok(Status::Valid),
            "rejected" => Ok(Status::Rejected),
            other => Err(FromSqlError::Other(Box::new(NotAStatus(other.to_string())))),
        }
    }
}
