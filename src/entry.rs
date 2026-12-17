// Copyright (c) 2019 Polyverse Corporation

use num_derive::FromPrimitive;
use std::error::Error;
use std::fmt::{Display, Error as FmtError, Formatter, Result as FmtResult, Write};
use std::time::Duration;
use strum_macros::{Display, EnumString};

#[cfg(feature = "extra-traits")]
use serde::{Deserialize, Serialize};

/// A parsed/structured entry from kernel log buffer
#[derive(PartialEq, Debug, Clone)]
pub struct Entry {
    // Log facility
    pub facility: Option<LogFacility>,

    // Log level
    pub level: Option<LogLevel>,

    // Log sequence number
    pub sequence_num: Option<usize>,

    // The amount of time since system bootstrapped
    pub timestamp_from_system_start: Option<Duration>,

    // Log message
    pub message: String,
}

impl Entry {
    pub fn to_faclev(&self) -> Option<u8> {
        match (self.facility, self.level) {
            (Some(facility), Some(level)) => Some(((facility as u8) << 3) + (level as u8)),
            _ => None,
        }
    }

    // Like so:
    // <5>a.out[4054]: segfault at 7ffd5503d358 ip 00007ffd5503d358 sp 00007ffd5503d258 error 15
    // OR
    // <5>[   233434.343533] a.out[4054]: segfault at 7ffd5503d358 ip 00007ffd5503d358 sp 00007ffd5503d258 error 15
    pub fn to_klog_str(&self) -> Result<String, FmtError> {
        if let Some(faclev) = self.to_faclev() {
            // +6 for buffer + capacity is 16+6 (for timestamp) + 2 (for []) + 2 (for <>) + 1 for facllev + message
            let mut retstr = String::with_capacity(35 + self.message.len());

            write!(retstr, "<{}>", faclev)?;

            if let Some(ts) = self.timestamp_from_system_start {
                write!(retstr, "[{: >16.6}] ", ts.as_secs_f64())?;
            }

            write!(retstr, "{}", self.message)?;

            Ok(retstr)
        } else {
            Ok(self.message.to_owned())
        }
    }

    // Like so:
    // 6,1,0,-;Command, line: BOOT_IMAGE=/boot/kernel console=ttyS0 console=ttyS1 page_poison=1 vsyscall=emulate panic=1 root=/dev/sr0 text
    //  LINE2=foobar
    //  LINE 3 = foobar ; with semicolon
    pub fn to_kmsg_str(&self) -> Result<String, FmtError> {
        if let Some(faclev) = self.to_faclev() {
            // +7 for buffer + capacity is 12 (for timestamp) + 5 (for punctuations) + 1 for facllev + message
            let mut retstr = String::with_capacity(25 + self.message.len());

            let sequence_num = self.sequence_num.unwrap_or(0);
            write!(retstr, "{},{},", faclev, sequence_num)?;

            if let Some(ts) = self.timestamp_from_system_start {
                write!(retstr, "{},-;", ts.as_micros())?;
            } else {
                retstr.push_str("0,-;");
            }

            write!(retstr, "{}", self.message)?;

            Ok(retstr)
        } else {
            Ok(self.message.to_string())
        }
    }
}

impl Display for Entry {
    fn fmt(&self, f: &mut Formatter) -> FmtResult {
        if let Some(ts) = self.timestamp_from_system_start {
            write!(f, "[{: >16.6}] ", ts.as_secs_f64())?
        }

        write!(f, "{}", self.message)
    }
}

/// Linux kmesg (kernel message buffer) Log Facility.
#[cfg_attr(feature = "extra-traits", derive(Serialize, Deserialize))]
#[derive(EnumString, Debug, PartialEq, Display, Copy, Clone, FromPrimitive)]
pub enum LogFacility {
    #[strum(serialize = "kern")]
    Kern = 0,

    #[strum(serialize = "user")]
    User,

    #[strum(serialize = "mail")]
    Mail,

    #[strum(serialize = "daemon")]
    Daemon,

    #[strum(serialize = "auth")]
    Auth,

    #[strum(serialize = "syslog")]
    Syslog,

    #[strum(serialize = "lpr")]
    Lpr,

    #[strum(serialize = "news")]
    News,

    #[strum(serialize = "uucp")]
    UUCP,

    #[strum(serialize = "cron")]
    Cron,

    #[strum(serialize = "authpriv")]
    AuthPriv,

    #[strum(serialize = "ftp")]
    FTP,

    #[strum(serialize = "ntp")]
    NTP,

    #[strum(serialize = "audit")]
    Audit,

    #[strum(serialize = "alert")]
    Alert,

    #[strum(serialize = "clock")]
    Clock,

    #[strum(serialize = "local0")]
    Local0,

    #[strum(serialize = "local1")]
    Local1,

    #[strum(serialize = "local2")]
    Local2,

    #[strum(serialize = "local3")]
    Local3,

    #[strum(serialize = "local4")]
    Local4,

    #[strum(serialize = "local5")]
    Local5,

    #[strum(serialize = "local6")]
    Local6,

    #[strum(serialize = "local7")]
    Local7,
}

/// Linux kmesg (kernel message buffer) Log Level.
#[cfg_attr(feature = "extra-traits", derive(Serialize, Deserialize))]
#[derive(EnumString, Debug, PartialEq, Display, Copy, Clone, FromPrimitive)]
pub enum LogLevel {
    #[strum(serialize = "emerg")]
    Emergency = 0,

    #[strum(serialize = "alert")]
    Alert,

    #[strum(serialize = "crit")]
    Critical,

    #[strum(serialize = "err")]
    Error,

    #[strum(serialize = "warn")]
    Warning,

    #[strum(serialize = "notice")]
    Notice,

    #[strum(serialize = "info")]
    Info,

    #[strum(serialize = "debug")]
    Debug,
}

#[derive(Debug)]
pub enum EntryParsingError {
    Completed,
    EventTooOld,
    Generic(String),
}
impl Error for EntryParsingError {}
impl Display for EntryParsingError {
    fn fmt(&self, f: &mut Formatter) -> FmtResult {
        write!(
            f,
            "KMsgParsingError:: {}",
            match self {
                Self::Completed => "Completed Parsing",
                Self::EventTooOld =>
                    "Event too old due to timestamp or sequence number (we've parsed newer messages than these)",
                Self::Generic(s) => s,
            }
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_traits::FromPrimitive;
    use std::str::FromStr;

    #[test]
    fn test_serialize_to_klog() {
        let entry_struct = Entry {
            timestamp_from_system_start: Some(Duration::from_secs_f64(24241.325252)),
            facility: Some(LogFacility::Kern),
            level: Some(LogLevel::Info),
            sequence_num: Some(10),
            message: "Test message".to_owned(),
        };
        let expected_serialization = "<6>[    24241.325252] Test message";

        let boxed_entry_struct = Box::new(entry_struct.clone());

        let printed_entry_struct = entry_struct.to_klog_str().unwrap();
        assert_eq!(printed_entry_struct, expected_serialization);

        let printed_boxed_entry_struct = boxed_entry_struct.to_klog_str().unwrap();
        assert_eq!(printed_boxed_entry_struct, expected_serialization);
    }

    #[test]
    fn test_serialize_to_kmsg() {
        let entry_struct = Entry {
            timestamp_from_system_start: Some(Duration::from_secs_f64(24241.325252)),
            facility: Some(LogFacility::Kern),
            level: Some(LogLevel::Info),
            sequence_num: Some(23),
            message: "Test message".to_owned(),
        };
        let expected_serialization = "6,23,24241325252,-;Test message";

        let boxed_entry_struct = Box::new(entry_struct.clone());

        let printed_entry_struct = entry_struct.to_kmsg_str().unwrap();
        assert_eq!(printed_entry_struct, expected_serialization);

        let printed_boxed_entry_struct = boxed_entry_struct.to_kmsg_str().unwrap();
        assert_eq!(printed_boxed_entry_struct, expected_serialization);
    }

    #[test]
    fn test_display() {
        let entry_struct = Entry {
            timestamp_from_system_start: Some(Duration::from_secs_f64(24241.325252)),
            facility: Some(LogFacility::Kern),
            level: Some(LogLevel::Info),
            sequence_num: Some(15),
            message: "Test message".to_owned(),
        };
        let expected_serialization = "[    24241.325252] Test message";

        let boxed_entry_struct = Box::new(entry_struct.clone());

        let printed_entry_struct = format!("{}", entry_struct);
        assert_eq!(printed_entry_struct, expected_serialization);

        let printed_boxed_entry_struct = format!("{}", boxed_entry_struct);
        assert_eq!(printed_boxed_entry_struct, expected_serialization);
    }

    #[test]
    fn test_log_facility_extended_from_u32() {
        assert_eq!(LogFacility::from_u32(12), Some(LogFacility::NTP));
        assert_eq!(LogFacility::from_u32(13), Some(LogFacility::Audit));
        assert_eq!(LogFacility::from_u32(14), Some(LogFacility::Alert));
        assert_eq!(LogFacility::from_u32(15), Some(LogFacility::Clock));
        assert_eq!(LogFacility::from_u32(16), Some(LogFacility::Local0));
        assert_eq!(LogFacility::from_u32(17), Some(LogFacility::Local1));
        assert_eq!(LogFacility::from_u32(18), Some(LogFacility::Local2));
        assert_eq!(LogFacility::from_u32(19), Some(LogFacility::Local3));
        assert_eq!(LogFacility::from_u32(20), Some(LogFacility::Local4));
        assert_eq!(LogFacility::from_u32(21), Some(LogFacility::Local5));
        assert_eq!(LogFacility::from_u32(22), Some(LogFacility::Local6));
        assert_eq!(LogFacility::from_u32(23), Some(LogFacility::Local7));
        assert_eq!(LogFacility::from_u32(24), None);
    }

    #[test]
    fn test_log_facility_extended_display_and_from_str() {
        let cases = [
            (LogFacility::NTP, "ntp"),
            (LogFacility::Audit, "audit"),
            (LogFacility::Alert, "alert"),
            (LogFacility::Clock, "clock"),
            (LogFacility::Local0, "local0"),
            (LogFacility::Local1, "local1"),
            (LogFacility::Local2, "local2"),
            (LogFacility::Local3, "local3"),
            (LogFacility::Local4, "local4"),
            (LogFacility::Local5, "local5"),
            (LogFacility::Local6, "local6"),
            (LogFacility::Local7, "local7"),
        ];
        for (facility, name) in cases {
            assert_eq!(facility.to_string(), name);
            assert_eq!(LogFacility::from_str(name), Ok(facility));
        }
    }
}
