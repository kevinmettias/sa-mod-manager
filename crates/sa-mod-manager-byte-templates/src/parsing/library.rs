//! The types of the usual library that are made of other types, written in the pattern
//! language itself. The functions of the library are in `natives`.

pub(super) const TYPES: &str = r##"
namespace std::mem {
    enum Endian : u8 { Native = 0, Big = 1, Little = 2 };
    struct Bytes<auto Count> { u8 bytes[Count]; };
    union Reinterpreter<From, To> { From from; To to; };
    using Section = u128;
    fn reached(u128 address) { return $ >= address; };
    struct AlignTo<auto Boundary> { padding[(Boundary - $ % Boundary) % Boundary]; } [[hidden]];
    struct MagicSearch<auto Wanted, Found> {
        s128 place = std::mem::find_string_in_range(0, $, std::mem::base_address() + std::mem::size(), Wanted);
        if (place < 0)
            break;
        $ = place;
        Found data [[inline]];
    };
}

namespace std::string {
    fn builtin_shown_text(ref auto text) { return text.data; };
    struct SizedStringBase<Size, Unit> {
        Size size;
        Unit data[size];
    } [[format("std::string::builtin_shown_text"), transform("std::string::builtin_shown_text")]];
    using SizedString<Size> = SizedStringBase<Size, char>;
    using SizedString16<Size> = SizedStringBase<Size, char16>;
}

namespace std::time {
    using EpochTime = u32;
    using Time = s128;
    bitfield DOSDate { day : 5; month : 4; year : 7; };
    bitfield DOSTime { seconds : 5; minutes : 6; hours : 5; };
    fn format_dos_date(auto date, str layout = "{}/{}/{}") { return std::format(layout, date.day, date.month, date.year + 1980); };
    fn format_dos_time(auto time, str layout = "{:02}:{:02}:{:02}") { return std::format(layout, time.hours, time.minutes, time.seconds * 2); };
    fn filetime_to_unix(u64 ticks) { return ticks / 10000000 - 11644473600; };
}

namespace std::core {
    enum BitfieldOrder : u8 { MostToLeastSignificant = 0, LeastToMostSignificant = 1 };
}

namespace std::ptr {
    struct NullablePtr<Target, Address> {
        Address pointerValue [[no_unique_address, hidden]];
        if (pointerValue == 0)
            Address address;
        else
            Target *data : Address;
    };
    struct NullableArrayPtr<Target, Address, auto Count> {
        Address pointerValue [[no_unique_address, hidden]];
        if (pointerValue == 0)
            Address address;
        else
            Target *data[Count] : Address;
    };
}

namespace std {
    struct Array<Entry, auto Count> { Entry array[Count]; };
    struct ByteSizedArray<Entry, auto Size> {
        auto end = addressof(this) + Size;
        Entry array[while($ < end)];
    };
}

namespace type {
    fn builtin_shown_color(ref auto color) {
        str alpha = "";
        if (std::core::has_member(color, "a"))
            alpha = std::format("{:02X}", color.a);
        return std::format("#{:02X}{:02X}{:02X}{}", color.r, color.g, color.b, alpha);
    };
    struct RGB8 { u8 r; u8 g; u8 b; }
        [[format("type::builtin_shown_color"), color(std::format("{:02X}{:02X}{:02X}", r, g, b))]];
    struct RGBA8 { u8 r; u8 g; u8 b; u8 a; }
        [[format("type::builtin_shown_color"), color(std::format("{:02X}{:02X}{:02X}", r, g, b))]];
    bitfield RGB565 { r : 5; g : 6; b : 5; };
    bitfield RGBA4 { r : 4; g : 4; b : 4; a : 4; };
    struct IPv6Address { be u16 groups[8]; };
}

namespace std::fxpt {
    using fixed32 = s32;
}
"##;
