//! The types each language has by itself.

use crate::natives::LibraryType;
use crate::syntax::{Scalar, TypeBase};
use sa_mod_manager_byte_editing::values::TextKind;

pub(super) fn of_patterns(name: &str) -> Option<TypeBase>
{
    // dispatch-table: allow: the names of a fixed vocabulary
    return Some(match name
    {
        "float" => TypeBase::Plain(Scalar::Real { bytes: 4 }),
        "double" => TypeBase::Plain(Scalar::Real { bytes: 8 }),
        "bool" => TypeBase::Plain(Scalar::Flag),
        "char" => TypeBase::Plain(Scalar::Character { bytes: 1 }),
        "char16" => TypeBase::Plain(Scalar::Character { bytes: 2 }),
        "str" => TypeBase::Str,
        "auto" => TypeBase::Auto,
        "padding" => TypeBase::Padding,
        _ => {
            let (is_signed, bits) = match (name.strip_prefix('u'), name.strip_prefix('s'))
            {
                (Some(bits), _) => (false, bits),
                (_, Some(bits)) => (true, bits),
                _ => return None,
            };
            let bytes = match bits
            {
                "8" => 1,
                "16" => 2,
                "24" => 3,
                "32" => 4,
                "48" => 6,
                "64" => 8,
                "96" => 12,
                "128" => 16,
                _ => return None,
            };
            TypeBase::Plain(Scalar::Whole { bytes, is_signed })
        }
    });
}

/// The types of the library that everybody uses, as far as each is one value.
/// `library::TYPES` has those that are made of others.
pub(super) fn of_library(path: &str) -> Option<TypeBase>
{
    // dispatch-table: allow: the names of a fixed vocabulary
    return Some(TypeBase::Library(match path
    {
        "type::Magic" => LibraryType::Magic,
        "type::Size" => LibraryType::Size(None),
        "type::Size8" => LibraryType::Size(Some(1)),
        "type::Size16" => LibraryType::Size(Some(2)),
        "type::Size32" => LibraryType::Size(Some(4)),
        "type::Size64" => LibraryType::Size(Some(8)),
        "type::Hex" => LibraryType::Radix(16),
        "type::Oct" => LibraryType::Radix(8),
        "type::Bin" => LibraryType::Radix(2),
        "type::Dec" => LibraryType::Radix(10),
        "type::GUID" | "type::UUID" => LibraryType::Guid,
        "type::time32_t" | "type::time_t" => LibraryType::UnixTime(4),
        "type::time64_t" => LibraryType::UnixTime(8),
        "type::DOSDate" => LibraryType::DosDate,
        "type::DOSTime" => LibraryType::DosTime,
        "type::FILETIME" => LibraryType::FileTime,
        "type::LEB128" | "type::uLEB128" => LibraryType::Leb128 { is_signed: false },
        "type::sLEB128" => LibraryType::Leb128 { is_signed: true },
        "type::float16" => return Some(TypeBase::Plain(Scalar::Real { bytes: 2 })),
        "type::IPv4Address" => LibraryType::Ipv4,
        "type::MACAddress" => LibraryType::Mac,
        "type::Path" | "type::UnixPath" | "type::DOSPath" | "std::string::NullString" => return Some(TypeBase::Ended(TextKind::Utf8)),
        "std::string::NullString16" => return Some(TypeBase::Ended(TextKind::Utf16)),
        _ => return None,
    }));
}

/// The names come in small and in large letters, and in nothing between.
pub(super) fn of_templates(name: &str) -> Option<TypeBase>
{
    let small = name.to_ascii_lowercase();
    if small != name && name.bytes().any(|byte| return byte.is_ascii_lowercase()) && name != "time_t"
    {
        return None;
    }
    // dispatch-table: allow: the names of a fixed vocabulary
    return Some(match small.as_str()
    {
        "char" => TypeBase::Plain(Scalar::Character { bytes: 1 }),
        "wchar_t" | "wchar" => TypeBase::Plain(Scalar::Character { bytes: 2 }),
        "byte" | "int8" | "__int8" | "int8_t" => TypeBase::Plain(Scalar::signed(1)),
        "uchar" | "ubyte" | "uint8" | "__uint8" | "uint8_t" => TypeBase::Plain(Scalar::unsigned(1)),
        "short" | "int16" | "__int16" | "int16_t" => TypeBase::Plain(Scalar::signed(2)),
        "ushort" | "uint16" | "word" | "__uint16" | "uint16_t" => TypeBase::Plain(Scalar::unsigned(2)),
        "int" | "int32" | "long" | "__int32" | "int32_t" => TypeBase::Plain(Scalar::signed(4)),
        "uint" | "uint32" | "ulong" | "dword" | "__uint32" | "uint32_t" => TypeBase::Plain(Scalar::unsigned(4)),
        "int64" | "__int64" | "quad" | "int64_t" => TypeBase::Plain(Scalar::signed(8)),
        "uint64" | "__uint64" | "uquad" | "qword" | "uint64_t" => TypeBase::Plain(Scalar::unsigned(8)),
        "bool" => TypeBase::Plain(Scalar::Flag),
        "hfloat" => TypeBase::Plain(Scalar::Real { bytes: 2 }),
        "float" => TypeBase::Plain(Scalar::Real { bytes: 4 }),
        "double" => TypeBase::Plain(Scalar::Real { bytes: 8 }),
        "string" => TypeBase::Ended(TextKind::Utf8),
        "wstring" => TypeBase::Ended(TextKind::Utf16),
        "void" => TypeBase::Nothing,
        "time_t" => TypeBase::Library(LibraryType::UnixTime(4)),
        "time64_t" => TypeBase::Library(LibraryType::UnixTime(8)),
        "dosdate" => TypeBase::Library(LibraryType::DosDate),
        "dostime" => TypeBase::Library(LibraryType::DosTime),
        "filetime" => TypeBase::Library(LibraryType::FileTime),
        "oletime" => TypeBase::Library(LibraryType::OleTime),
        "guid" => TypeBase::Library(LibraryType::Guid),
        _ => return None,
    });
}

/// `unsigned long` and what else is written in two words.
pub(super) fn of_width(bytes: u8, is_signed: bool) -> TypeBase
{
    return TypeBase::Plain(Scalar::Whole { bytes, is_signed });
}

/// The bits of a field that is only given a name and a width.
pub(super) fn of_bits(is_signed: bool) -> TypeBase
{
    return TypeBase::Plain(Scalar::Whole { bytes: 16, is_signed });
}
