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
        "hex::type::Json" | "builtin::hex::dec::Json" => LibraryType::Json,
        "type::Path" | "type::UnixPath" | "type::DOSPath" | "std::string::NullString" => return Some(TypeBase::Ended(TextKind::Utf8)),
        "std::string::NullString16" => return Some(TypeBase::Ended(TextKind::Utf16)),
        _ => return of_other_languages(path),
    }));
}

/// The names that numbers have in the programs whose files are read. The library has them in
/// files of their own, which only few patterns ask for and none contradicts.
fn of_other_languages(name: &str) -> Option<TypeBase>
{
    let (is_signed, bytes) = match name
    {
        "BYTE" | "UCHAR" | "UINT8" | "uint8_t" => (false, 1),
        "INT8" | "int8_t" | "i8" => (true, 1),
        "WORD" | "USHORT" | "UINT16" | "ATOM" | "uint16_t" => (false, 2),
        "SHORT" | "INT16" | "short" | "int16_t" | "i16" => (true, 2),
        "DWORD" | "DWORD32" | "UINT" | "UINT32" | "ULONG" | "ULONG32" | "uint32_t" | "char32_t" => (false, 4),
        "INT" | "INT32" | "LONG" | "LONG32" | "HRESULT" | "int" | "long" | "int32_t" | "i32" => (true, 4),
        "QWORD" | "DWORD64" | "DWORDLONG" | "UINT64" | "ULONG64" | "ULONGLONG" | "uint64_t" | "__uint64_t" => (false, 8),
        // Everything that says how large something in memory is, or where.
        name if ["SIZE_T", "PVOID", "HANDLE", "HINSTANCE", "size_t", "uintptr_t", "usize"].contains(&name) => (false, 8),
        "INT64" | "LONG64" | "LONGLONG" | "SSIZE_T" | "int64_t" | "__int64_t" | "ssize_t" | "intptr_t" | "ptrdiff_t" | "i64" | "isize" => (true, 8),
        "uint128_t" | "__uint128_t" => (false, 16),
        "int128_t" | "__int128_t" | "i128" => (true, 16),
        "FLOAT" | "f32" => return Some(TypeBase::Plain(Scalar::Real { bytes: 4 })),
        "f64" => return Some(TypeBase::Plain(Scalar::Real { bytes: 8 })),
        "BOOL" | "BOOLEAN" => return Some(TypeBase::Plain(Scalar::Flag)),
        "CHAR" | "CCHAR" | "char8_t" => return Some(TypeBase::Plain(Scalar::Character { bytes: 1 })),
        "wchar_t" | "char16_t" => return Some(TypeBase::Plain(Scalar::Character { bytes: 2 })),
        _ => return None,
    };
    return Some(of_width(bytes, is_signed));
}

/// The names come in small and in large letters, and in nothing between.
pub(super) fn of_templates(name: &str) -> Option<TypeBase>
{
    // What functions of the 010 Editor give back, and an instruction, which is shown as the
    // bytes that it is made of.
    match name
    {
        "TFindResults" | "TFileList" | "TKeywordList" | "TOpenOptions" => return Some(TypeBase::Auto),
        "Opcode" | "OPCODE" => return Some(TypeBase::Plain(Scalar::unsigned(1))),
        _ => {}
    }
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
