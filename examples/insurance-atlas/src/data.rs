//! Exact dataset, formatting helpers, and theme palettes ported from the HTML reference.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewTab {
    Overview,
    Authenticity,
    Recovery,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimeRange {
    M1,
    M3,
    M6,
    M12,
}

impl TimeRange {
    pub const ALL: [Self; 4] = [Self::M1, Self::M3, Self::M6, Self::M12];

    pub fn factor(self) -> f64 {
        match self {
            Self::M1 => 0.16,
            Self::M3 => 0.34,
            Self::M6 => 0.62,
            Self::M12 => 1.0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::M1 => "۱ ماه",
            Self::M3 => "۳ ماه",
            Self::M6 => "۶ ماه",
            Self::M12 => "۱۲ ماه",
        }
    }

    pub fn is_default(self) -> bool {
        self == Self::M12
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapLens {
    All,
    Pending,
    Advance,
    Other,
}

impl MapLens {
    pub const ALL: [Self; 4] = [Self::All, Self::Pending, Self::Advance, Self::Other];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "تراکم کل",
            Self::Pending => "معوق",
            Self::Advance => "علی‌الحساب",
            Self::Other => "سایر",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthViewMode {
    Cards,
    Table,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecDistMode {
    Amounts,
    Branches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecSortKey {
    Cases,
    TotalAmount,
    Recovered,
    Share,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub dark: bool,
    pub bg0: u32,
    pub bg1: u32,
    pub bg2: u32,
    pub glass: u32,
    pub glass_strong: u32,
    pub glass_hover: u32,
    pub border: u32,
    pub border_hi: u32,
    pub txt1: u32,
    pub txt2: u32,
    pub txt3: u32,
    pub cyan: u32,
    pub cyan_dim: u32,
    pub teal: u32,
    pub emerald: u32,
    pub emerald_dim: u32,
    pub amber: u32,
    pub amber_dim: u32,
    pub rose: u32,
    pub rose_dim: u32,
    pub violet: u32,
    pub violet_dim: u32,
    pub map_stroke: u32,
    pub map_sea_1: u32,
    pub map_sea_2: u32,
    pub map_bg: u32,
    pub shadow_float: u32,
    pub shadow_glow: u32,
}

impl Palette {
    pub const DARK: Self = Self {
        dark: true,
        bg0: 0x060913,
        bg1: 0x0B1120,
        bg2: 0x111A2E,
        glass: rustx::rgba(0x0F172A, 184),
        glass_strong: rustx::rgba(0x0F172A, 232),
        glass_hover: rustx::rgba(0x1E293B, 220),
        border: rustx::rgba(0x94A3B8, 38),
        border_hi: rustx::rgba(0x38BDF8, 95),
        txt1: 0xF8FAFC,
        txt2: 0x94A3B8,
        txt3: 0x64748B,
        cyan: 0x22D3EE,
        cyan_dim: rustx::rgba(0x22D3EE, 36),
        teal: 0x14B8A6,
        emerald: 0x10B981,
        emerald_dim: rustx::rgba(0x10B981, 38),
        amber: 0xF59E0B,
        amber_dim: rustx::rgba(0xF59E0B, 38),
        rose: 0xF43F5E,
        rose_dim: rustx::rgba(0xF43F5E, 41),
        violet: 0x8B5CF6,
        violet_dim: rustx::rgba(0x8B5CF6, 41),
        map_stroke: 0x090E1A,
        map_sea_1: rustx::rgba(0x0EA5E9, 58),
        map_sea_2: rustx::rgba(0x0EA5E9, 8),
        map_bg: 0x0A1324,
        shadow_float: rustx::rgba(0x000000, 145),
        shadow_glow: rustx::rgba(0x22D3EE, 85),
    };

    pub const LIGHT: Self = Self {
        dark: false,
        bg0: 0xEFF3F9,
        bg1: 0xF8FAFC,
        bg2: 0xFFFFFF,
        glass: rustx::rgba(0xFFFFFF, 214),
        glass_strong: rustx::rgba(0xFFFFFF, 244),
        glass_hover: rustx::rgba(0xF1F5F9, 242),
        border: rustx::rgba(0x0F172A, 24),
        border_hi: rustx::rgba(0x0E7490, 98),
        txt1: 0x0F172A,
        txt2: 0x475569,
        txt3: 0x94A3B8,
        cyan: 0x0891B2,
        cyan_dim: rustx::rgba(0x0891B2, 30),
        teal: 0x0D9488,
        emerald: 0x059669,
        emerald_dim: rustx::rgba(0x059669, 30),
        amber: 0xD97706,
        amber_dim: rustx::rgba(0xD97706, 30),
        rose: 0xE11D48,
        rose_dim: rustx::rgba(0xE11D48, 30),
        violet: 0x6D28D9,
        violet_dim: rustx::rgba(0x6D28D9, 30),
        map_stroke: 0xFFFFFF,
        map_sea_1: rustx::rgba(0x38BDF8, 88),
        map_sea_2: rustx::rgba(0x38BDF8, 12),
        map_bg: 0xF3F8FC,
        shadow_float: rustx::rgba(0x0F172A, 34),
        shadow_glow: rustx::rgba(0x0891B2, 62),
    };

    pub fn heat_color(self, level: u8) -> u32 {
        if self.dark {
            match level {
                1 => 0x1E293B,
                2 => 0x7F1D1D,
                3 => 0xB91C1C,
                4 => 0xE11D48,
                5 => 0xF43F5E,
                6 => 0xFB7185,
                _ => 0x1E293B,
            }
        } else {
            match level {
                1 => 0xFDF5F5,
                2 => 0xF6746A,
                3 => 0xEF4B3F,
                4 => 0xD31A12,
                5 => 0x960C09,
                6 => 0x580607,
                _ => 0xFDF5F5,
            }
        }
    }
}

pub fn to_fa(input: &str) -> String {
    const FA: [char; 10] = ['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];
    input
        .chars()
        .map(|c| {
            if let Some(d) = c.to_digit(10) {
                FA[d as usize]
            } else {
                c
            }
        })
        .collect()
}

pub fn fmt_int_fa(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + 1);
    if neg {
        out.push('-');
    }
    let len = digits.len();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    to_fa(&out)
}

pub fn fmt_num(n: f64) -> String {
    fmt_int_fa(n.round() as i64)
}

pub fn fmt_short(n: f64) -> String {
    if n >= 1e9 {
        format!("{}B", to_fa(&format!("{:.1}", n / 1e9)))
    } else if n >= 1e6 {
        format!("{}M", to_fa(&format!("{}", (n / 1e6).round() as i64)))
    } else {
        fmt_num(n)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProvinceData {
    pub id: &'static str,
    pub fa: &'static str,
    pub lines: Option<(&'static str, &'static str)>,
    pub level: u8,
    pub cases: i64,
    pub pending: i64,
    pub advance: i64,
    pub other: i64,
    pub share: i64,
    pub cause: &'static str,
    pub duration: &'static str,
    pub auth_issued: i64,
    pub auth_top: &'static str,
    pub assessed: i64,
    pub assessor_top: &'static str,
    pub paid: f64,
    pub pay_type: &'static str,
    pub recoverable: f64,
    pub remaining: f64,
    pub lx: f64,
    pub ly: f64,
    pub rot: f64,
    pub size: &'static str,
    pub beacon: bool,
}

impl ProvinceData {
    pub fn lens_level(&self, lens: MapLens) -> u8 {
        match lens {
            MapLens::All => self.level,
            MapLens::Pending => {
                if self.pending >= 11 {
                    6
                } else if self.pending >= 9 {
                    5
                } else if self.pending >= 7 {
                    4
                } else if self.pending >= 5 {
                    3
                } else if self.pending >= 3 {
                    2
                } else {
                    1
                }
            }
            MapLens::Advance => {
                if self.advance >= 34 {
                    6
                } else if self.advance >= 28 {
                    5
                } else if self.advance >= 22 {
                    4
                } else if self.advance >= 16 {
                    3
                } else if self.advance >= 11 {
                    2
                } else {
                    1
                }
            }
            MapLens::Other => {
                if self.other >= 18 {
                    6
                } else if self.other >= 15 {
                    5
                } else if self.other >= 13 {
                    4
                } else if self.other >= 10 {
                    3
                } else if self.other >= 7 {
                    2
                } else {
                    1
                }
            }
        }
    }
}

pub const COUNTRY_ALL: ProvinceData = ProvinceData {
    id: "all",
    fa: "کل کشور",
    lines: None,
    level: 6,
    cases: 500,
    pending: 8,
    advance: 28,
    other: 16,
    share: 40,
    cause: "سرعت غیرمجاز",
    duration: "۲ ماه",
    auth_issued: 300,
    auth_top: "کلانتری",
    assessed: 300,
    assessor_top: "پزشک معتمد",
    paid: 1400e6,
    pay_type: "علی‌الحساب",
    recoverable: 3800e6,
    remaining: 400e6,
    lx: 0.,
    ly: 0.,
    rot: 0.,
    size: "",
    beacon: false,
};

pub const IRAN_DATA: &[ProvinceData] = &[
    ProvinceData {
        id: "Tehran",
        fa: "تهران",
        lines: None,
        level: 6,
        cases: 145,
        pending: 14,
        advance: 48,
        other: 25,
        share: 29,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 118,
        auth_top: "کلانتری",
        assessed: 112,
        assessor_top: "پزشک معتمد",
        paid: 520e6,
        pay_type: "علی‌الحساب",
        recoverable: 1250e6,
        remaining: 140e6,
        lx: 259.,
        ly: 185.,
        rot: 0.,
        size: "sm",
        beacon: true,
    },
    ProvinceData {
        id: "Alborz",
        fa: "البرز",
        lines: None,
        level: 6,
        cases: 108,
        pending: 10,
        advance: 35,
        other: 18,
        share: 21,
        cause: "فاصله طولی",
        duration: "۱ ماه",
        auth_issued: 84,
        auth_top: "کلانتری",
        assessed: 79,
        assessor_top: "پزشک معتمد",
        paid: 310e6,
        pay_type: "علی‌الحساب",
        recoverable: 780e6,
        remaining: 92e6,
        lx: 230.,
        ly: 165.,
        rot: 0.,
        size: "xs",
        beacon: false,
    },
    ProvinceData {
        id: "Esfahan",
        fa: "اصفهان",
        lines: None,
        level: 6,
        cases: 118,
        pending: 11,
        advance: 39,
        other: 21,
        share: 23,
        cause: "عدم توجه به جلو",
        duration: "۲ ماه",
        auth_issued: 94,
        auth_top: "کلانتری",
        assessed: 88,
        assessor_top: "پزشک معتمد",
        paid: 380e6,
        pay_type: "علی‌الحساب",
        recoverable: 940e6,
        remaining: 110e6,
        lx: 286.,
        ly: 292.,
        rot: 0.,
        size: "",
        beacon: true,
    },
    ProvinceData {
        id: "Khuzestan",
        fa: "خوزستان",
        lines: None,
        level: 6,
        cases: 112,
        pending: 12,
        advance: 36,
        other: 19,
        share: 22,
        cause: "انحراف به چپ",
        duration: "۳ ماه",
        auth_issued: 86,
        auth_top: "پاسگاه انتظامی",
        assessed: 82,
        assessor_top: "کارشناس رسمی",
        paid: 340e6,
        pay_type: "نهایی",
        recoverable: 820e6,
        remaining: 95e6,
        lx: 171.,
        ly: 350.,
        rot: 0.,
        size: "",
        beacon: true,
    },
    ProvinceData {
        id: "Kermanshah",
        fa: "کرمانشاه",
        lines: None,
        level: 6,
        cases: 96,
        pending: 9,
        advance: 31,
        other: 16,
        share: 19,
        cause: "تجاوز از سرعت",
        duration: "۲ ماه",
        auth_issued: 74,
        auth_top: "کلانتری",
        assessed: 71,
        assessor_top: "پزشک معتمد",
        paid: 270e6,
        pay_type: "علی‌الحساب",
        recoverable: 680e6,
        remaining: 82e6,
        lx: 89.,
        ly: 230.,
        rot: 0.,
        size: "sm",
        beacon: true,
    },
    ProvinceData {
        id: "Hamadan",
        fa: "همدان",
        lines: None,
        level: 6,
        cases: 92,
        pending: 8,
        advance: 29,
        other: 15,
        share: 18,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 69,
        auth_top: "فرماندهی انتظامی",
        assessed: 66,
        assessor_top: "پزشک معتمد",
        paid: 245e6,
        pay_type: "علی‌الحساب",
        recoverable: 610e6,
        remaining: 74e6,
        lx: 154.,
        ly: 212.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Ilam",
        fa: "ایلام",
        lines: None,
        level: 6,
        cases: 88,
        pending: 9,
        advance: 27,
        other: 14,
        share: 17,
        cause: "خواب‌آلودگی",
        duration: "۳ ماه",
        auth_issued: 62,
        auth_top: "پاسگاه انتظامی",
        assessed: 58,
        assessor_top: "کارشناس رسمی",
        paid: 210e6,
        pay_type: "نهایی",
        recoverable: 530e6,
        remaining: 68e6,
        lx: 98.,
        ly: 288.,
        rot: 35.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Golestan",
        fa: "گلستان",
        lines: None,
        level: 5,
        cases: 94,
        pending: 10,
        advance: 30,
        other: 16,
        share: 18,
        cause: "حق تقدم",
        duration: "۲ ماه",
        auth_issued: 71,
        auth_top: "کلانتری",
        assessed: 67,
        assessor_top: "پزشک معتمد",
        paid: 260e6,
        pay_type: "علی‌الحساب",
        recoverable: 640e6,
        remaining: 79e6,
        lx: 374.,
        ly: 108.,
        rot: -32.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "North-Khorasan",
        fa: "خراسان شمالی",
        lines: None,
        level: 5,
        cases: 90,
        pending: 8,
        advance: 28,
        other: 15,
        share: 17,
        cause: "سبقت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 66,
        auth_top: "فرماندهی انتظامی",
        assessed: 63,
        assessor_top: "پزشک معتمد",
        paid: 230e6,
        pay_type: "علی‌الحساب",
        recoverable: 590e6,
        remaining: 70e6,
        lx: 444.,
        ly: 104.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Fars",
        fa: "فارس",
        lines: None,
        level: 4,
        cases: 78,
        pending: 7,
        advance: 26,
        other: 14,
        share: 16,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 64,
        auth_top: "کلانتری",
        assessed: 61,
        assessor_top: "پزشک معتمد",
        paid: 225e6,
        pay_type: "علی‌الحساب",
        recoverable: 560e6,
        remaining: 65e6,
        lx: 318.,
        ly: 438.,
        rot: 0.,
        size: "",
        beacon: true,
    },
    ProvinceData {
        id: "East-Azarbaijan",
        fa: "آذربایجان شرقی",
        lines: Some(("آذربایجان", "شرقی")),
        level: 3,
        cases: 64,
        pending: 6,
        advance: 22,
        other: 12,
        share: 13,
        cause: "عدم توجه به جلو",
        duration: "۲ ماه",
        auth_issued: 52,
        auth_top: "کلانتری",
        assessed: 49,
        assessor_top: "پزشک معتمد",
        paid: 190e6,
        pay_type: "علی‌الحساب",
        recoverable: 480e6,
        remaining: 58e6,
        lx: 90.,
        ly: 82.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "West-Azarbaijan",
        fa: "آذربایجان غربی",
        lines: None,
        level: 3,
        cases: 61,
        pending: 6,
        advance: 20,
        other: 11,
        share: 12,
        cause: "انحراف به چپ",
        duration: "۳ ماه",
        auth_issued: 48,
        auth_top: "پاسگاه انتظامی",
        assessed: 45,
        assessor_top: "کارشناس رسمی",
        paid: 175e6,
        pay_type: "نهایی",
        recoverable: 440e6,
        remaining: 52e6,
        lx: 36.,
        ly: 124.,
        rot: 65.,
        size: "xs",
        beacon: false,
    },
    ProvinceData {
        id: "Ardebil",
        fa: "اردبیل",
        lines: None,
        level: 3,
        cases: 56,
        pending: 5,
        advance: 19,
        other: 10,
        share: 11,
        cause: "لغزندگی جاده",
        duration: "۲ ماه",
        auth_issued: 44,
        auth_top: "کلانتری",
        assessed: 42,
        assessor_top: "پزشک معتمد",
        paid: 155e6,
        pay_type: "علی‌الحساب",
        recoverable: 390e6,
        remaining: 46e6,
        lx: 135.,
        ly: 68.,
        rot: 45.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Zanjan",
        fa: "زنجان",
        lines: None,
        level: 3,
        cases: 54,
        pending: 5,
        advance: 18,
        other: 10,
        share: 11,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 41,
        auth_top: "فرماندهی انتظامی",
        assessed: 39,
        assessor_top: "پزشک معتمد",
        paid: 148e6,
        pay_type: "علی‌الحساب",
        recoverable: 360e6,
        remaining: 44e6,
        lx: 146.,
        ly: 148.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Qom",
        fa: "قم",
        lines: None,
        level: 3,
        cases: 52,
        pending: 5,
        advance: 17,
        other: 9,
        share: 10,
        cause: "خواب‌آلودگی",
        duration: "۱ ماه",
        auth_issued: 39,
        auth_top: "کلانتری",
        assessed: 37,
        assessor_top: "پزشک معتمد",
        paid: 142e6,
        pay_type: "علی‌الحساب",
        recoverable: 340e6,
        remaining: 41e6,
        lx: 238.,
        ly: 218.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Semnan",
        fa: "سمنان",
        lines: None,
        level: 2,
        cases: 42,
        pending: 4,
        advance: 15,
        other: 8,
        share: 8,
        cause: "خواب‌آلودگی",
        duration: "۲ ماه",
        auth_issued: 34,
        auth_top: "پاسگاه انتظامی",
        assessed: 32,
        assessor_top: "پزشک معتمد",
        paid: 120e6,
        pay_type: "علی‌الحساب",
        recoverable: 290e6,
        remaining: 35e6,
        lx: 364.,
        ly: 180.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Kordestan",
        fa: "کردستان",
        lines: None,
        level: 2,
        cases: 40,
        pending: 4,
        advance: 14,
        other: 8,
        share: 8,
        cause: "سبقت غیرمجاز",
        duration: "۳ ماه",
        auth_issued: 31,
        auth_top: "کلانتری",
        assessed: 29,
        assessor_top: "کارشناس رسمی",
        paid: 112e6,
        pay_type: "نهایی",
        recoverable: 270e6,
        remaining: 33e6,
        lx: 98.,
        ly: 180.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Markazi",
        fa: "مرکزی",
        lines: None,
        level: 2,
        cases: 38,
        pending: 4,
        advance: 13,
        other: 7,
        share: 8,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 29,
        auth_top: "کلانتری",
        assessed: 28,
        assessor_top: "پزشک معتمد",
        paid: 108e6,
        pay_type: "علی‌الحساب",
        recoverable: 260e6,
        remaining: 31e6,
        lx: 204.,
        ly: 234.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Lorestan",
        fa: "لرستان",
        lines: None,
        level: 2,
        cases: 36,
        pending: 3,
        advance: 13,
        other: 7,
        share: 7,
        cause: "انحراف به چپ",
        duration: "۲ ماه",
        auth_issued: 28,
        auth_top: "پاسگاه انتظامی",
        assessed: 26,
        assessor_top: "پزشک معتمد",
        paid: 102e6,
        pay_type: "علی‌الحساب",
        recoverable: 245e6,
        remaining: 29e6,
        lx: 152.,
        ly: 270.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Razavi-Khorasan",
        fa: "خراسان رضوی",
        lines: None,
        level: 1,
        cases: 22,
        pending: 2,
        advance: 9,
        other: 5,
        share: 4,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 19,
        auth_top: "کلانتری",
        assessed: 18,
        assessor_top: "پزشک معتمد",
        paid: 85e6,
        pay_type: "علی‌الحساب",
        recoverable: 210e6,
        remaining: 24e6,
        lx: 510.,
        ly: 182.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "South-Khorasan",
        fa: "خراسان جنوبی",
        lines: None,
        level: 1,
        cases: 18,
        pending: 2,
        advance: 7,
        other: 4,
        share: 4,
        cause: "خواب‌آلودگی",
        duration: "۲ ماه",
        auth_issued: 15,
        auth_top: "پاسگاه انتظامی",
        assessed: 14,
        assessor_top: "کارشناس رسمی",
        paid: 68e6,
        pay_type: "نهایی",
        recoverable: 175e6,
        remaining: 21e6,
        lx: 516.,
        ly: 308.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Yazd",
        fa: "یزد",
        lines: None,
        level: 1,
        cases: 19,
        pending: 2,
        advance: 8,
        other: 4,
        share: 4,
        cause: "عدم توجه به جلو",
        duration: "۱ ماه",
        auth_issued: 16,
        auth_top: "کلانتری",
        assessed: 15,
        assessor_top: "پزشک معتمد",
        paid: 72e6,
        pay_type: "علی‌الحساب",
        recoverable: 185e6,
        remaining: 22e6,
        lx: 380.,
        ly: 338.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Kerman",
        fa: "کرمان",
        lines: None,
        level: 1,
        cases: 21,
        pending: 2,
        advance: 8,
        other: 5,
        share: 4,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 17,
        auth_top: "فرماندهی انتظامی",
        assessed: 16,
        assessor_top: "پزشک معتمد",
        paid: 78e6,
        pay_type: "علی‌الحساب",
        recoverable: 195e6,
        remaining: 23e6,
        lx: 452.,
        ly: 422.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Sistan-and-Baluchestan",
        fa: "سیستان و بلوچستان",
        lines: None,
        level: 1,
        cases: 16,
        pending: 2,
        advance: 6,
        other: 4,
        share: 3,
        cause: "سبقت غیرمجاز",
        duration: "۳ ماه",
        auth_issued: 13,
        auth_top: "پاسگاه انتظامی",
        assessed: 12,
        assessor_top: "کارشناس رسمی",
        paid: 62e6,
        pay_type: "نهایی",
        recoverable: 160e6,
        remaining: 19e6,
        lx: 572.,
        ly: 524.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Hormozgan",
        fa: "هرمزگان",
        lines: None,
        level: 1,
        cases: 17,
        pending: 2,
        advance: 7,
        other: 4,
        share: 3,
        cause: "حق تقدم",
        duration: "۲ ماه",
        auth_issued: 14,
        auth_top: "کلانتری",
        assessed: 13,
        assessor_top: "پزشک معتمد",
        paid: 65e6,
        pay_type: "علی‌الحساب",
        recoverable: 168e6,
        remaining: 20e6,
        lx: 424.,
        ly: 524.,
        rot: 0.,
        size: "",
        beacon: false,
    },
    ProvinceData {
        id: "Bushehr",
        fa: "بوشهر",
        lines: None,
        level: 1,
        cases: 14,
        pending: 1,
        advance: 6,
        other: 3,
        share: 3,
        cause: "سرعت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 12,
        auth_top: "کلانتری",
        assessed: 11,
        assessor_top: "پزشک معتمد",
        paid: 54e6,
        pay_type: "علی‌الحساب",
        recoverable: 140e6,
        remaining: 17e6,
        lx: 248.,
        ly: 458.,
        rot: 56.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Gilan",
        fa: "گیلان",
        lines: None,
        level: 1,
        cases: 20,
        pending: 2,
        advance: 8,
        other: 5,
        share: 4,
        cause: "لغزندگی جاده",
        duration: "۲ ماه",
        auth_issued: 17,
        auth_top: "کلانتری",
        assessed: 16,
        assessor_top: "پزشک معتمد",
        paid: 74e6,
        pay_type: "علی‌الحساب",
        recoverable: 190e6,
        remaining: 22e6,
        lx: 186.,
        ly: 116.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Mazandaran",
        fa: "مازندران",
        lines: None,
        level: 1,
        cases: 21,
        pending: 2,
        advance: 9,
        other: 5,
        share: 4,
        cause: "عدم توجه به جلو",
        duration: "۲ ماه",
        auth_issued: 18,
        auth_top: "کلانتری",
        assessed: 17,
        assessor_top: "پزشک معتمد",
        paid: 79e6,
        pay_type: "علی‌الحساب",
        recoverable: 202e6,
        remaining: 24e6,
        lx: 284.,
        ly: 152.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Qazvin",
        fa: "قزوین",
        lines: None,
        level: 1,
        cases: 15,
        pending: 1,
        advance: 6,
        other: 3,
        share: 3,
        cause: "سرعت غیرمجاز",
        duration: "۱ ماه",
        auth_issued: 13,
        auth_top: "پاسگاه انتظامی",
        assessed: 12,
        assessor_top: "پزشک معتمد",
        paid: 58e6,
        pay_type: "علی‌الحساب",
        recoverable: 148e6,
        remaining: 18e6,
        lx: 192.,
        ly: 160.,
        rot: 0.,
        size: "sm",
        beacon: false,
    },
    ProvinceData {
        id: "Chahar-Mahall-and-Bakhtiari",
        fa: "چهارمحال و بختیاری",
        lines: None,
        level: 1,
        cases: 12,
        pending: 1,
        advance: 5,
        other: 3,
        share: 2,
        cause: "سبقت غیرمجاز",
        duration: "۲ ماه",
        auth_issued: 10,
        auth_top: "پاسگاه انتظامی",
        assessed: 9,
        assessor_top: "کارشناس رسمی",
        paid: 48e6,
        pay_type: "نهایی",
        recoverable: 125e6,
        remaining: 15e6,
        lx: 222.,
        ly: 334.,
        rot: 43.,
        size: "xs",
        beacon: false,
    },
    ProvinceData {
        id: "Kohgiluyeh-and-Buyer-Ahmad",
        fa: "کهگیلویه و بویراحمد",
        lines: Some(("کهگیلویه و", "بویراحمد")),
        level: 1,
        cases: 11,
        pending: 1,
        advance: 4,
        other: 3,
        share: 2,
        cause: "انحراف به چپ",
        duration: "۲ ماه",
        auth_issued: 9,
        auth_top: "پاسگاه انتظامی",
        assessed: 8,
        assessor_top: "کارشناس رسمی",
        paid: 44e6,
        pay_type: "نهایی",
        recoverable: 118e6,
        remaining: 14e6,
        lx: 230.,
        ly: 378.,
        rot: 42.,
        size: "xs",
        beacon: false,
    },
];

pub fn find_province(id: &str) -> &'static ProvinceData {
    if id == "all" {
        return &COUNTRY_ALL;
    }
    IRAN_DATA
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&COUNTRY_ALL)
}

#[derive(Clone, Copy, Debug)]
pub struct MonthlyAuth {
    pub month: &'static str,
    pub value: i64,
}

pub const MONTHLY_AUTH: &[MonthlyAuth] = &[
    MonthlyAuth {
        month: "فروردین",
        value: 42,
    },
    MonthlyAuth {
        month: "اردیبهشت",
        value: 58,
    },
    MonthlyAuth {
        month: "خرداد",
        value: 74,
    },
    MonthlyAuth {
        month: "تیر",
        value: 112,
    },
    MonthlyAuth {
        month: "مرداد",
        value: 187,
    },
    MonthlyAuth {
        month: "شهریور",
        value: 134,
    },
    MonthlyAuth {
        month: "مهر",
        value: 96,
    },
    MonthlyAuth {
        month: "آبان",
        value: 82,
    },
    MonthlyAuth {
        month: "آذر",
        value: 68,
    },
    MonthlyAuth {
        month: "دی",
        value: 55,
    },
    MonthlyAuth {
        month: "بهمن",
        value: 64,
    },
    MonthlyAuth {
        month: "اسفند",
        value: 79,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct AuthorityData {
    pub id: &'static str,
    pub name: &'static str,
    pub val: i64,
    pub color: u32,
}

pub const AUTHORITIES: &[AuthorityData] = &[
    AuthorityData {
        id: "kalantari",
        name: "کلانتری",
        val: 120,
        color: 0x64748B,
    },
    AuthorityData {
        id: "pasgah",
        name: "پاسگاه انتظامی",
        val: 100,
        color: 0x0EA5E9,
    },
    AuthorityData {
        id: "farmandehi",
        name: "فرماندهی انتظامی",
        val: 85,
        color: 0xFACC15,
    },
    AuthorityData {
        id: "bazporsi",
        name: "بازپرسی",
        val: 75,
        color: 0xF43F5E,
    },
    AuthorityData {
        id: "ejraiat",
        name: "اجرائیات تصادفات",
        val: 68,
        color: 0x8B5CF6,
    },
    AuthorityData {
        id: "dadyari",
        name: "دادیاری",
        val: 54,
        color: 0x10B981,
    },
    AuthorityData {
        id: "ahkam",
        name: "اجرای احکام",
        val: 40,
        color: 0xF97316,
    },
];

#[derive(Clone, Copy, Debug)]
pub struct BranchData {
    pub id: &'static str,
    pub name: &'static str,
    pub val: i64,
}

pub const BRANCHES: &[BranchData] = &[
    BranchData {
        id: "tw",
        name: "تهران غرب",
        val: 147,
    },
    BranchData {
        id: "ab",
        name: "آبدانان",
        val: 135,
    },
    BranchData {
        id: "sh",
        name: "تهران - شمیرانات",
        val: 128,
    },
    BranchData {
        id: "kj",
        name: "البرز - کرج",
        val: 119,
    },
    BranchData {
        id: "tn",
        name: "تهران - شمال",
        val: 104,
    },
    BranchData {
        id: "ms",
        name: "خراسان - مشهد",
        val: 94,
    },
    BranchData {
        id: "is",
        name: "اصفهان - مرکزی",
        val: 82,
    },
    BranchData {
        id: "sr",
        name: "فارس - شیراز",
        val: 71,
    },
];

#[derive(Clone, Debug)]
pub struct ProvinceListItem {
    pub id: &'static str,
    pub name: &'static str,
    pub branches: i64,
    pub count: i64,
    pub share: i64,
    pub delta: f64,
    pub cases: i64,
    pub total_amount: f64,
    pub recovered: f64,
}

pub fn province_list() -> Vec<ProvinceListItem> {
    IRAN_DATA
        .iter()
        .enumerate()
        .map(|(idx, p)| ProvinceListItem {
            id: p.id,
            name: p.fa,
            branches: 6 + ((idx as i64 * 3) % 24),
            count: p.auth_issued * 3,
            share: p.share,
            delta: if idx % 3 == 0 { -17.3 } else { 5.7 },
            cases: p.cases * 2,
            total_amount: p.recoverable,
            recovered: (p.recoverable * 0.62).round(),
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub struct LegalCause {
    pub label: &'static str,
    pub val: i64,
}

#[derive(Clone, Copy, Debug)]
pub struct RecArticle {
    pub id: &'static str,
    pub name: &'static str,
    pub count: i64,
    pub color: u32,
    pub causes: &'static [LegalCause],
}

pub const REC_ARTICLES: &[RecArticle] = &[
    RecArticle {
        id: "13",
        name: "ماده ۱۳",
        count: 20,
        color: 0x64748B,
        causes: &[
            LegalCause {
                label: "خسارت بدنی شخص ثالث",
                val: 112,
            },
            LegalCause {
                label: "تاخیر در پرداخت دیه",
                val: 88,
            },
            LegalCause {
                label: "عدم پوشش تکمیلی",
                val: 64,
            },
            LegalCause {
                label: "سایر مصادیق ماده ۱۳",
                val: 41,
            },
        ],
    },
    RecArticle {
        id: "14",
        name: "ماده ۱۴",
        count: 20,
        color: 0x0EA5E9,
        causes: &[
            LegalCause {
                label: "عدم توجه به جلو",
                val: 136,
            },
            LegalCause {
                label: "تغییر مسیر ناگهانی",
                val: 120,
            },
            LegalCause {
                label: "دور زدن در محل ممنوع",
                val: 77,
            },
            LegalCause {
                label: "حرکت به طور مارپیچ",
                val: 63,
            },
            LegalCause {
                label: "سایر",
                val: 54,
            },
        ],
    },
    RecArticle {
        id: "15",
        name: "ماده ۱۵",
        count: 20,
        color: 0xFACC15,
        causes: &[
            LegalCause {
                label: "رانندگی در حالت مستی",
                val: 128,
            },
            LegalCause {
                label: "نداشتن گواهینامه معتبر",
                val: 114,
            },
            LegalCause {
                label: "سرقت خودرو توسط مقصر",
                val: 89,
            },
            LegalCause {
                label: "ایجاد حادثه عمدی",
                val: 64,
            },
            LegalCause {
                label: "سایر",
                val: 42,
            },
        ],
    },
    RecArticle {
        id: "16",
        name: "ماده ۱۶",
        count: 20,
        color: 0xF43F5E,
        causes: &[
            LegalCause {
                label: "عدم تناسب وسیله نقلیه",
                val: 122,
            },
            LegalCause {
                label: "بکسل غیرمجاز",
                val: 95,
            },
            LegalCause {
                label: "نقص فنی عمدی",
                val: 71,
            },
            LegalCause {
                label: "سایر مصادیق ماده ۱۶",
                val: 48,
            },
        ],
    },
    RecArticle {
        id: "18",
        name: "ماده ۱۸",
        count: 20,
        color: 0x8B5CF6,
        causes: &[
            LegalCause {
                label: "تاخیر در اعلام خسارت",
                val: 118,
            },
            LegalCause {
                label: "تغییر کاربری وسیله",
                val: 96,
            },
            LegalCause {
                label: "حمل بار غیرمجاز",
                val: 82,
            },
            LegalCause {
                label: "عدم همکاری بازیافت",
                val: 59,
            },
            LegalCause {
                label: "سایر",
                val: 46,
            },
        ],
    },
];

#[derive(Clone, Copy, Debug)]
pub struct RecAmountBand {
    pub label: &'static str,
    pub cases: i64,
    pub val: i64,
}

pub const REC_AMOUNTS: &[RecAmountBand] = &[
    RecAmountBand {
        label: "+ ۱۰۰۰ میلیون تومان",
        cases: 420,
        val: 146,
    },
    RecAmountBand {
        label: "۸۰۰ - ۱۰۰۰ میلیون",
        cases: 395,
        val: 138,
    },
    RecAmountBand {
        label: "۶۰۰ - ۸۰۰ میلیون",
        cases: 380,
        val: 131,
    },
    RecAmountBand {
        label: "۴۰۰ - ۶۰۰ میلیون",
        cases: 310,
        val: 113,
    },
    RecAmountBand {
        label: "۲۰۰ - ۴۰۰ میلیون",
        cases: 265,
        val: 101,
    },
    RecAmountBand {
        label: "۰ - ۲۰۰ میلیون",
        cases: 215,
        val: 94,
    },
];

pub fn build_csv() -> String {
    let mut csv = String::from(
        "\u{FEFF}\"استان\",\"پرونده\",\"اصالت صادر شده\",\"قابل بازیافت (ریال)\",\"سهم کشور\"\n",
    );
    for p in province_list() {
        csv.push_str(&format!(
            "\"{}\",\"{}\",\"{}\",\"{}\",\"{}%\"\n",
            p.name, p.cases, p.count, p.total_amount as i64, p.share
        ));
    }
    csv
}
