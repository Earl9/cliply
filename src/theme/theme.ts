// Cliply theme tokens — calibrated after pingdotgg/t3code
// Default: Zinc Light (#fcfcfc / #fafafa / #ffffff) & Obsidian Dark (#060607 / #0a0a0b / #111113)
// Curated palettes include T3 Default, Grove, Ocean, Ember, Iris, Rose, plus legacy Cliply presets.

export type CliplyThemeName =
  | "t3-code"
  | "t3-grove"
  | "t3-ocean"
  | "t3-ember"
  | "t3-iris"
  | "t3-chat"
  | "jade-mist"
  | "coral-pulse"
  | "system-blue"
  | "lake-blue"
  | "indigo-spark"
  | "purple-default"
  | "magenta-pop"
  | "rose-violet"
  | "coral-orange"
  | "amber-glow"
  | "lime-punch"
  | "mint-green"
  | "teal-fresh";

export type CliplyThemeDarkSurfacePreset = {
  primary?: string;
  primaryHover?: string;
  primaryActive?: string;
  primaryOnSoft?: string;
  primaryText?: string;
  appBg: string;
  windowBg: string;
  panelBg: string;
  cardBg: string;
  inputBg: string;
  mutedBg: string;
  codeBg?: string;
  border: string;
  borderStrong: string;
  divider: string;
  text: string;
  bodyText: string;
  textSecondary: string;
  muted: string;
  placeholder: string;
  disabledText: string;
};

export type CliplyThemeTokens = {
  name: CliplyThemeName;
  label: string;
  description: string;

  // Brand colors
  primary: string;
  primaryHover: string;
  primaryActive: string;
  primarySoft: string;
  primaryBorder: string;
  primaryBorderSelected?: string;
  /// Text drawn on top of a `primary` fill.
  primaryText: string;
  /// Accent darkened/lightened enough to be readable as text on surfaces & `primarySoft`.
  primaryOnSoft?: string;

  // Neutral surfaces
  appBg: string;
  windowBg: string;
  panelBg: string;
  cardBg: string;
  inputBg: string;
  mutedBg: string;
  codeBg?: string;

  // Borders and rings
  border: string;
  borderStrong: string;
  divider: string;
  focusBorder?: string;
  focusRing: string;

  // Text
  text: string;
  bodyText?: string;
  textSecondary: string;
  muted: string;
  placeholder: string;
  disabledText: string;

  // Semantic colors
  success: string;
  successSoft: string;
  warning: string;
  warningSoft: string;
  danger: string;
  dangerSoft: string;
  info: string;
  infoSoft: string;

  // Shadows
  shadowWindow: string;
  shadowPanel: string;
  shadowCardHover: string;
  shadowSelected: string;

  // Theme preview swatch color (and optional canvas swatch for theme picker)
  swatch: string;
  swatchCanvas?: string;
  swatchSurface?: string;

  // Optional mode-specific dark surface calibration (e.g. T3 Obsidian, Grove Forest, Ember Espresso)
  darkSurface?: CliplyThemeDarkSurfacePreset;
};

export type CliplyThemeMode = "light" | "dark" | "system";
export type CliplyResolvedThemeMode = "light" | "dark";
export type CliplyAutoThemeSource = "system-accent" | "wallpaper";
export type CliplyAutoThemeIntensity = "soft" | "normal" | "vivid";
export type CliplyAutoThemeApplyScope = "accent-only" | "full-theme";

export type CliplyAutoThemeSettings = {
  enabled: boolean;
  source: CliplyAutoThemeSource;
  intensity: CliplyAutoThemeIntensity;
  applyScope: CliplyAutoThemeApplyScope;
};

export type CliplyAutoThemeColorSources = {
  systemAccent?: string | null;
};

export const DEFAULT_THEME_NAME: CliplyThemeName = "t3-code";

export const CLIPLY_THEME_STORAGE_KEY = "cliply.theme.name";

export const DEFAULT_AUTO_THEME_SETTINGS: CliplyAutoThemeSettings = {
  enabled: false,
  source: "system-accent",
  intensity: "normal",
  applyScope: "accent-only",
};

const AUTO_THEME_FALLBACK_COLORS: Record<CliplyAutoThemeSource, string> = {
  "system-accent": "#1B4ED8",
  wallpaper: "#2D7D5E",
};

let themeTransitionResetTimer: number | undefined;
let lastAppliedVars: Record<string, string> | null = null;
let lastAppliedThemeMeta: { name: string; mode: CliplyResolvedThemeMode } | null = null;

// T3 Code Zinc Light neutral ramp (shared across standard & accent-only palettes)
const T3_LIGHT_NEUTRALS = {
  appBg: "#FCFCFC",
  windowBg: "#FAFAFA",
  panelBg: "#FAFAFA",
  cardBg: "#FFFFFF",
  inputBg: "#FFFFFF",
  mutedBg: "#F4F4F5",
  codeBg: "#FAFAFA",

  border: "#E4E4E7",
  borderStrong: "#D4D4D8",
  divider: "#ECECEF",

  text: "#18181B",
  bodyText: "#27272A",
  textSecondary: "#52525B",
  muted: "#71717A",
  placeholder: "#A1A1AA",
  disabledText: "#A1A1AA",

  success: "#059669",
  successSoft: "#ECFDF5",
  warning: "#B45309",
  warningSoft: "#FFFBEB",
  danger: "#DC2626",
  dangerSoft: "#FEF2F2",

  shadowWindow: "0 20px 50px -16px rgba(0, 0, 0, 0.14), 0 2px 8px rgba(0, 0, 0, 0.05)",
  shadowPanel: "0 1px 2px rgba(0, 0, 0, 0.04)",
  shadowCardHover: "0 1px 3px rgba(0, 0, 0, 0.06)",
  shadowSelected: "0 1px 2px rgba(0, 0, 0, 0.04)",
} as const;

// T3 Code True Obsidian Dark neutral ramp
const T3_DARK_NEUTRALS: CliplyThemeDarkSurfacePreset = {
  appBg: "#060607",
  windowBg: "#0A0A0B",
  panelBg: "#0A0A0B",
  cardBg: "#111113",
  inputBg: "#111113",
  mutedBg: "#18181B",
  codeBg: "#0C0C0E",

  border: "#222225",
  borderStrong: "#323237",
  divider: "#19191C",

  text: "#F4F4F5",
  bodyText: "#D4D4D8",
  textSecondary: "#A1A1AA",
  muted: "#84848D",
  placeholder: "#63636B",
  disabledText: "#52525B",
};

export const CLIPLY_THEMES: Record<CliplyThemeName, CliplyThemeTokens> = {
  "t3-code": {
    name: "t3-code",
    label: "默认",
    description: "中性锌白与纯黑曜石，搭配钴蓝强调色。",

    primary: "#1B4ED8",
    primaryHover: "#285BE0",
    primaryActive: "#1742B8",
    primarySoft: "#EEF2FC",
    primaryBorder: "#C5D4FA",
    primaryBorderSelected: "#9DB8F7",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#1B4ED8",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(27, 78, 216, 0.15)",
    info: "#1B4ED8",
    infoSoft: "#EEF2FC",

    swatch: "#1B4ED8",
    swatchCanvas: "#FCFCFC",
    swatchSurface: "#18181B",

    darkSurface: {
      ...T3_DARK_NEUTRALS,
      primary: "#346BF1",
      primaryHover: "#487BF4",
      primaryActive: "#2B5CE0",
      primaryOnSoft: "#7EA5FA",
      primaryText: "#FFFFFF",
    },
  },

  "t3-grove": {
    name: "t3-grove",
    label: "Grove 林间",
    description: "温润灰绿纸面与深林墨绿，克制而沉静。",

    primary: "#287D5C",
    primaryHover: "#318E6A",
    primaryActive: "#20694D",
    primarySoft: "#EAF4EE",
    primaryBorder: "#BFE0CE",
    primaryBorderSelected: "#97CEB1",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#1F684C",

    ...T3_LIGHT_NEUTRALS,
    appBg: "#F6FAF7",
    windowBg: "#F1F6F3",
    panelBg: "#F1F6F3",
    cardBg: "#FAFDFB",
    inputBg: "#FAFDFB",
    mutedBg: "#E9F1EC",
    codeBg: "#F3F8F5",
    border: "#DCE6E0",
    borderStrong: "#C6D5CC",
    divider: "#E5EDE8",
    text: "#18211C",
    bodyText: "#28332D",
    textSecondary: "#526158",
    muted: "#65756B",
    placeholder: "#89988F",

    focusRing: "rgba(40, 125, 92, 0.16)",
    info: "#287D5C",
    infoSoft: "#EAF4EE",

    swatch: "#287D5C",
    swatchCanvas: "#F1F6F3",
    swatchSurface: "#111A15",

    darkSurface: {
      primary: "#4AC494",
      primaryHover: "#5FD0A4",
      primaryActive: "#3CB284",
      primaryOnSoft: "#6AD5AA",
      primaryText: "#0B1913",
      appBg: "#0B120F",
      windowBg: "#0E1612",
      panelBg: "#0E1612",
      cardBg: "#141E19",
      inputBg: "#141E19",
      mutedBg: "#1B2822",
      codeBg: "#101915",
      border: "#22332B",
      borderStrong: "#31473D",
      divider: "#192620",
      text: "#ECF4EF",
      bodyText: "#CEDAD3",
      textSecondary: "#95A89D",
      muted: "#7D9186",
      placeholder: "#5B6E64",
      disabledText: "#47574E",
    },
  },

  "t3-ocean": {
    name: "t3-ocean",
    label: "Ocean 沧海",
    description: "冷冽蓝灰底色与海蓝点缀，如制图蓝晒般清晰。",

    primary: "#2664B4",
    primaryHover: "#3373C5",
    primaryActive: "#1F559C",
    primarySoft: "#ECF2FA",
    primaryBorder: "#C5D8F2",
    primaryBorderSelected: "#9ABCEB",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#1E549B",

    ...T3_LIGHT_NEUTRALS,
    appBg: "#F7F9FC",
    windowBg: "#F1F5FA",
    panelBg: "#F1F5FA",
    cardBg: "#FCFDFE",
    inputBg: "#FCFDFE",
    mutedBg: "#E9EFF7",
    codeBg: "#F4F7FB",
    border: "#DCE4EE",
    borderStrong: "#C6D2E2",
    divider: "#E5ECF4",
    text: "#181E29",
    bodyText: "#28303E",
    textSecondary: "#525D70",
    muted: "#657184",
    placeholder: "#8B97A8",

    focusRing: "rgba(38, 100, 180, 0.16)",
    info: "#2664B4",
    infoSoft: "#ECF2FA",

    swatch: "#2664B4",
    swatchCanvas: "#F1F5FA",
    swatchSurface: "#0F1622",

    darkSurface: {
      primary: "#5B9BF0",
      primaryHover: "#72AAF4",
      primaryActive: "#4888DF",
      primaryOnSoft: "#7DB1F6",
      primaryText: "#0A1320",
      appBg: "#0A0F17",
      windowBg: "#0D131D",
      panelBg: "#0D131D",
      cardBg: "#131B28",
      inputBg: "#131B28",
      mutedBg: "#1A2434",
      codeBg: "#0F1621",
      border: "#212D40",
      borderStrong: "#30415C",
      divider: "#182231",
      text: "#EEF3FA",
      bodyText: "#CDD7E6",
      textSecondary: "#93A2B8",
      muted: "#7A89A1",
      placeholder: "#59677E",
      disabledText: "#465266",
    },
  },

  "t3-ember": {
    name: "t3-ember",
    label: "Ember 余烬",
    description: "暖白羊皮纸质感与赤铜强调色，温和舒缓。",

    primary: "#B85329",
    primaryHover: "#C96136",
    primaryActive: "#9E4520",
    primarySoft: "#FAF0EB",
    primaryBorder: "#EFD0C2",
    primaryBorderSelected: "#E3B39D",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#9A431F",

    ...T3_LIGHT_NEUTRALS,
    appBg: "#FAF8F6",
    windowBg: "#F5F1ED",
    panelBg: "#F5F1ED",
    cardBg: "#FEFCFB",
    inputBg: "#FEFCFB",
    mutedBg: "#EFEAE5",
    codeBg: "#F7F4F1",
    border: "#E6DFD8",
    borderStrong: "#D6CCC3",
    divider: "#EDE7E2",
    text: "#211B18",
    bodyText: "#332B26",
    textSecondary: "#615650",
    muted: "#756962",
    placeholder: "#9B8E87",

    focusRing: "rgba(184, 83, 41, 0.16)",
    info: "#B85329",
    infoSoft: "#FAF0EB",

    swatch: "#B85329",
    swatchCanvas: "#F5F1ED",
    swatchSurface: "#1D1613",

    darkSurface: {
      primary: "#E58257",
      primaryHover: "#ED956E",
      primaryActive: "#D47045",
      primaryOnSoft: "#F09B75",
      primaryText: "#1C0F0A",
      appBg: "#100C0A",
      windowBg: "#14100E",
      panelBg: "#14100E",
      cardBg: "#1B1613",
      inputBg: "#1B1613",
      mutedBg: "#241D1A",
      codeBg: "#171210",
      border: "#2E2520",
      borderStrong: "#40342E",
      divider: "#221B18",
      text: "#F5EFEA",
      bodyText: "#DDD3CC",
      textSecondary: "#A89B93",
      muted: "#8F827A",
      placeholder: "#695E57",
      disabledText: "#544A44",
    },
  },

  "t3-iris": {
    name: "t3-iris",
    label: "Iris 鸢尾",
    description: "冷调矿物紫灰与沉稳鸢尾紫，锐利而不张扬。",

    primary: "#6846C6",
    primaryHover: "#7858D2",
    primaryActive: "#5839AE",
    primarySoft: "#F2EFFB",
    primaryBorder: "#D6CDF5",
    primaryBorderSelected: "#BCB0EE",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#5637AD",

    ...T3_LIGHT_NEUTRALS,
    appBg: "#F9F8FC",
    windowBg: "#F4F2F9",
    panelBg: "#F4F2F9",
    cardBg: "#FDFCFE",
    inputBg: "#FDFCFE",
    mutedBg: "#ECE9F5",
    codeBg: "#F6F4FA",
    border: "#E1DDEA",
    borderStrong: "#CEC8DE",
    divider: "#EAE7F2",
    text: "#1B1824",
    bodyText: "#2D2939",
    textSecondary: "#5B556B",
    muted: "#6E677F",
    placeholder: "#948DA6",

    focusRing: "rgba(104, 70, 198, 0.16)",
    info: "#6846C6",
    infoSoft: "#F2EFFB",

    swatch: "#6846C6",
    swatchCanvas: "#F4F2F9",
    swatchSurface: "#171324",

    darkSurface: {
      primary: "#9D80F5",
      primaryHover: "#AF96F7",
      primaryActive: "#8B6BE8",
      primaryOnSoft: "#B39BF8",
      primaryText: "#120D22",
      appBg: "#0D0B14",
      windowBg: "#110E19",
      panelBg: "#110E19",
      cardBg: "#171423",
      inputBg: "#171423",
      mutedBg: "#201C30",
      codeBg: "#13101D",
      border: "#29233D",
      borderStrong: "#3A3254",
      divider: "#1F1A2E",
      text: "#F2EFF9",
      bodyText: "#D5CFE3",
      textSecondary: "#9E96B3",
      muted: "#857D9B",
      placeholder: "#615A75",
      disabledText: "#4C465D",
    },
  },

  "t3-chat": {
    name: "t3-chat",
    label: "Rose 绯樱",
    description: "柔和玫瑰纸面与浆果玫红，细腻温润。",

    primary: "#C4256B",
    primaryHover: "#D3377C",
    primaryActive: "#AA1D5B",
    primarySoft: "#FCEFF5",
    primaryBorder: "#F4C9DC",
    primaryBorderSelected: "#EAA7C5",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#A21B56",

    ...T3_LIGHT_NEUTRALS,
    appBg: "#FCF8FB",
    windowBg: "#F7EFF5",
    panelBg: "#F7EFF5",
    cardBg: "#FFFDFF",
    inputBg: "#FFFDFF",
    mutedBg: "#F0E5EE",
    codeBg: "#F9F3F8",
    border: "#E8DAE5",
    borderStrong: "#D9C3D5",
    divider: "#EFE4ED",
    text: "#241722",
    bodyText: "#362533",
    textSecondary: "#685164",
    muted: "#7D6378",
    placeholder: "#A2899D",

    focusRing: "rgba(196, 37, 107, 0.16)",
    info: "#C4256B",
    infoSoft: "#FCEFF5",

    swatch: "#C4256B",
    swatchCanvas: "#F7EFF5",
    swatchSurface: "#1E141E",

    darkSurface: {
      primary: "#EC5F9C",
      primaryHover: "#F277AC",
      primaryActive: "#DA4888",
      primaryOnSoft: "#F484B4",
      primaryText: "#1E0914",
      appBg: "#110B11",
      windowBg: "#150F16",
      panelBg: "#150F16",
      cardBg: "#1D151E",
      inputBg: "#1D151E",
      mutedBg: "#261C27",
      codeBg: "#181119",
      border: "#322433",
      borderStrong: "#443246",
      divider: "#261B27",
      text: "#F7EFF6",
      bodyText: "#E0D1DE",
      textSecondary: "#AC96A9",
      muted: "#927C8F",
      placeholder: "#6D596A",
      disabledText: "#564654",
    },
  },

  "jade-mist": {
    name: "jade-mist",
    label: "青瓷",
    description: "中性白底搭配清新青瓷强调色。",

    primary: "#2F966D",
    primaryHover: "#3AA77C",
    primaryActive: "#257D5A",
    primarySoft: "#EAF7F1",
    primaryBorder: "#C1E6D6",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#1F7453",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(47, 150, 109, 0.16)",
    info: "#2F966D",
    infoSoft: "#EAF7F1",

    swatch: "#2F966D",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "coral-pulse": {
    name: "coral-pulse",
    label: "珊瑚红",
    description: "中性界面搭配温润珊瑚红强调色。",

    primary: "#DF5D4C",
    primaryHover: "#E67061",
    primaryActive: "#CC4B3A",
    primarySoft: "#FDF0EE",
    primaryBorder: "#F7CFC9",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#B83F30",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(223, 93, 76, 0.16)",
    info: "#DF5D4C",
    infoSoft: "#FDF0EE",

    swatch: "#DF5D4C",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "system-blue": {
    name: "system-blue",
    label: "系统蓝",
    description: "Windows 风格冷调蓝强调色。",

    primary: "#2563EB",
    primaryHover: "#3B76F0",
    primaryActive: "#1D4ED8",
    primarySoft: "#EEF4FF",
    primaryBorder: "#C7DBFE",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#1D4ED8",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(37, 99, 235, 0.16)",
    info: "#2563EB",
    infoSoft: "#EEF4FF",

    swatch: "#2563EB",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "lake-blue": {
    name: "lake-blue",
    label: "深湖蓝",
    description: "沉稳灰调深蓝，专业而克制。",

    primary: "#3D6FA8",
    primaryHover: "#4B7EB8",
    primaryActive: "#315D91",
    primarySoft: "#EDF3FA",
    primaryBorder: "#C4D7EE",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#2D598C",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(61, 111, 168, 0.16)",
    info: "#3D6FA8",
    infoSoft: "#EDF3FA",

    swatch: "#3D6FA8",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "indigo-spark": {
    name: "indigo-spark",
    label: "靛蓝",
    description: "明晰靛蓝强调色。",

    primary: "#4F46E5",
    primaryHover: "#635BEA",
    primaryActive: "#4338CA",
    primarySoft: "#F0EFFD",
    primaryBorder: "#D0CEFA",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#4338CA",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(79, 70, 229, 0.16)",
    info: "#4F46E5",
    infoSoft: "#F0EFFD",

    swatch: "#4F46E5",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "purple-default": {
    name: "purple-default",
    label: "罗兰紫",
    description: "沉稳紫罗兰强调色。",

    primary: "#7C3AED",
    primaryHover: "#8D52F0",
    primaryActive: "#6D28D9",
    primarySoft: "#F3EFFE",
    primaryBorder: "#DDD0FC",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#6D28D9",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(124, 58, 237, 0.16)",
    info: "#7C3AED",
    infoSoft: "#F3EFFE",

    swatch: "#7C3AED",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "magenta-pop": {
    name: "magenta-pop",
    label: "洋红",
    description: "高对比洋红强调色。",

    primary: "#BE2677",
    primaryHover: "#CD3888",
    primaryActive: "#A31E65",
    primarySoft: "#FCEEF5",
    primaryBorder: "#F4C6DF",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#9C1C60",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(190, 38, 119, 0.16)",
    info: "#BE2677",
    infoSoft: "#FCEEF5",

    swatch: "#BE2677",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "rose-violet": {
    name: "rose-violet",
    label: "玫红",
    description: "柔和玫瑰粉强调色。",

    primary: "#C2466B",
    primaryHover: "#CE5A7D",
    primaryActive: "#AC385A",
    primarySoft: "#FCF0F4",
    primaryBorder: "#F4CBD8",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#9F3253",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(194, 70, 107, 0.16)",
    info: "#C2466B",
    infoSoft: "#FCF0F4",

    swatch: "#C2466B",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "coral-orange": {
    name: "coral-orange",
    label: "赤橙",
    description: "暖调赤橙强调色。",

    primary: "#D25E28",
    primaryHover: "#DD6E3B",
    primaryActive: "#B84F1E",
    primarySoft: "#FDF1EB",
    primaryBorder: "#F7D3C2",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#AC481A",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(210, 94, 40, 0.16)",
    info: "#D25E28",
    infoSoft: "#FDF1EB",

    swatch: "#D25E28",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "amber-glow": {
    name: "amber-glow",
    label: "琥珀金",
    description: "内敛暖琥珀强调色。",

    primary: "#B47812",
    primaryHover: "#C4861C",
    primaryActive: "#99640D",
    primarySoft: "#FAF3E6",
    primaryBorder: "#EEDBB7",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#8D5B0A",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(180, 120, 18, 0.16)",
    info: "#B47812",
    infoSoft: "#FAF3E6",

    swatch: "#B47812",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "lime-punch": {
    name: "lime-punch",
    label: "青柠",
    description: "明快草绿强调色。",

    primary: "#5B8E23",
    primaryHover: "#699F2E",
    primaryActive: "#4D791C",
    primarySoft: "#F0F6E9",
    primaryBorder: "#D2E5BC",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#477019",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(91, 142, 35, 0.16)",
    info: "#5B8E23",
    infoSoft: "#F0F6E9",

    swatch: "#5B8E23",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "mint-green": {
    name: "mint-green",
    label: "薄荷绿",
    description: "清透薄荷绿强调色。",

    primary: "#1F9668",
    primaryHover: "#2AA776",
    primaryActive: "#197F57",
    primarySoft: "#E9F7F1",
    primaryBorder: "#BFE6D6",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#167550",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(31, 150, 104, 0.16)",
    info: "#1F9668",
    infoSoft: "#E9F7F1",

    swatch: "#1F9668",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },

  "teal-fresh": {
    name: "teal-fresh",
    label: "苍青",
    description: "克制青碧强调色。",

    primary: "#16847E",
    primaryHover: "#1E9690",
    primaryActive: "#12706B",
    primarySoft: "#E8F5F4",
    primaryBorder: "#BDE3E1",
    primaryText: "#FFFFFF",
    primaryOnSoft: "#0F6964",

    ...T3_LIGHT_NEUTRALS,
    focusRing: "rgba(22, 132, 126, 0.16)",
    info: "#16847E",
    infoSoft: "#E8F5F4",

    swatch: "#16847E",
    swatchCanvas: "#FAFAFA",
    swatchSurface: "#18181B",
  },
};

export const CLIPLY_THEME_OPTIONS = Object.values(CLIPLY_THEMES);

export const RECOMMENDED_THEME_NAMES: CliplyThemeName[] = [
  "t3-code",
  "t3-grove",
  "t3-ocean",
  "t3-ember",
  "t3-iris",
  "t3-chat",
];

export function isCliplyThemeName(value: unknown): value is CliplyThemeName {
  return typeof value === "string" && value in CLIPLY_THEMES;
}

export function getCliplyTheme(name: CliplyThemeName): CliplyThemeTokens {
  return CLIPLY_THEMES[name] ?? CLIPLY_THEMES[DEFAULT_THEME_NAME];
}

export function getCliplyThemeWithAccent(
  name: CliplyThemeName,
  accentColor?: string | null,
  mode: CliplyResolvedThemeMode = "light",
): CliplyThemeTokens {
  const theme = getCliplyThemeForMode(name, mode);
  const accent = normalizeHexColor(accentColor);

  if (!accent || accent.toLowerCase() === theme.primary.toLowerCase()) {
    return theme;
  }

  // Also check against the light base primary so switching to dark mode keeps
  // the theme's calibrated dark accent when the user hasn't customized it.
  const baseLight = getCliplyTheme(name);
  if (mode === "dark" && accent.toLowerCase() === baseLight.primary.toLowerCase()) {
    return theme;
  }

  const rgb = hexToRgb(accent);
  if (!rgb) {
    return theme;
  }

  if (mode === "dark") {
    return withDarkAccent(theme, accent);
  }

  return {
    ...theme,
    primary: accent,
    primaryHover: mixHex(accent, "#000000", 0.1),
    primaryActive: mixHex(accent, "#000000", 0.2),
    primarySoft: mixHex(accent, "#FFFFFF", 0.91),
    primaryBorder: mixHex(accent, "#FFFFFF", 0.72),
    primaryBorderSelected: mixHex(accent, "#FFFFFF", 0.56),
    primaryText: readableTextForAccent(accent),
    primaryOnSoft: readableAccentOnLightSurface(accent),
    focusRing: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.16)`,
    shadowSelected: `0 1px 2px rgba(0, 0, 0, 0.04)`,
    swatch: accent,
  };
}

export function getAutoThemeColor(
  autoTheme?: Partial<CliplyAutoThemeSettings> | null,
  colorSources?: CliplyAutoThemeColorSources | null,
): string {
  const settings = normalizeAutoThemeSettings(autoTheme);
  const sourceColor = readAutoThemeSourceColor(settings.source, colorSources);
  return adjustAutoThemeColor(sourceColor, settings.intensity);
}

export function getCliplyThemeWithAutoTheme(
  name: CliplyThemeName,
  autoTheme?: Partial<CliplyAutoThemeSettings> | null,
  colorSources?: CliplyAutoThemeColorSources | null,
  mode: CliplyResolvedThemeMode = "light",
): CliplyThemeTokens {
  const settings = normalizeAutoThemeSettings(autoTheme);
  if (!settings.enabled) {
    return getCliplyThemeForMode(name, mode);
  }

  const accent = getAutoThemeColor(settings, colorSources);
  if (settings.applyScope === "accent-only") {
    return getCliplyThemeWithAccent(name, accent, mode);
  }

  const accentTheme = getCliplyThemeWithAccent(name, accent, mode);
  if (mode === "dark") {
    return {
      ...accentTheme,
      appBg: mixHex(accent, "#060608", 0.95),
      windowBg: mixHex(accent, "#0A0A0C", 0.95),
      panelBg: mixHex(accent, "#0E0E12", 0.95),
      cardBg: mixHex(accent, "#131318", 0.94),
      mutedBg: mixHex(accent, "#1A1A20", 0.92),
      border: mixHex(accent, "#2A2A32", 0.88),
      borderStrong: mixHex(accent, "#3C3C46", 0.82),
      divider: mixHex(accent, "#1D1D24", 0.9),
    };
  }

  return {
    ...accentTheme,
    appBg: mixHex(accent, "#FCFCFC", 0.97),
    windowBg: mixHex(accent, "#FAFAFA", 0.96),
    panelBg: mixHex(accent, "#FAFAFA", 0.96),
    mutedBg: mixHex(accent, "#F4F4F5", 0.95),
    border: mixHex(accent, "#E4E4E7", 0.9),
    borderStrong: mixHex(accent, "#D4D4D8", 0.85),
    divider: mixHex(accent, "#ECECEF", 0.92),
  };
}

export function resolveCliplyThemeFromSettings(settings: {
  theme?: string | null;
  themeName?: string | null;
  accentColor?: string | null;
  autoTheme?: Partial<CliplyAutoThemeSettings> | null;
  autoThemeColorSources?: CliplyAutoThemeColorSources | null;
  systemPrefersDark?: boolean | null;
}): CliplyThemeTokens {
  const themeName = isCliplyThemeName(settings.themeName)
    ? settings.themeName
    : DEFAULT_THEME_NAME;
  const autoTheme = normalizeAutoThemeSettings(settings.autoTheme);
  const mode = resolveThemeMode(settings.theme, settings.systemPrefersDark);

  if (autoTheme.enabled) {
    return getCliplyThemeWithAutoTheme(
      themeName,
      autoTheme,
      settings.autoThemeColorSources,
      mode,
    );
  }

  return getCliplyThemeWithAccent(themeName, settings.accentColor, mode);
}

export function normalizeAutoThemeSettings(
  value?: Partial<CliplyAutoThemeSettings> | null,
): CliplyAutoThemeSettings {
  return {
    enabled: Boolean(value?.enabled),
    source:
      value?.source === "system-accent" || value?.source === "wallpaper"
        ? value.source
        : DEFAULT_AUTO_THEME_SETTINGS.source,
    intensity:
      value?.intensity === "soft" ||
      value?.intensity === "normal" ||
      value?.intensity === "vivid"
        ? value.intensity
        : DEFAULT_AUTO_THEME_SETTINGS.intensity,
    applyScope:
      value?.applyScope === "full-theme" || value?.applyScope === "accent-only"
        ? value.applyScope
        : DEFAULT_AUTO_THEME_SETTINGS.applyScope,
  };
}

export function resolveThemeMode(
  mode?: string | null,
  systemPrefersDark?: boolean | null,
): CliplyResolvedThemeMode {
  if (mode === "dark") {
    return "dark";
  }
  if (mode === "system") {
    return systemPrefersDark ? "dark" : "light";
  }
  return "light";
}

export function getCliplyThemeForMode(
  name: CliplyThemeName,
  mode: CliplyResolvedThemeMode = "light",
): CliplyThemeTokens {
  const theme = getCliplyTheme(name);
  return mode === "dark" ? createDarkThemeTokens(theme) : theme;
}

export function getStoredCliplyThemeName(): CliplyThemeName {
  if (typeof window === "undefined") return DEFAULT_THEME_NAME;

  const stored = window.localStorage.getItem(CLIPLY_THEME_STORAGE_KEY);
  return isCliplyThemeName(stored) ? stored : DEFAULT_THEME_NAME;
}

export function storeCliplyThemeName(name: CliplyThemeName): void {
  if (typeof window === "undefined") return;
  window.localStorage.setItem(CLIPLY_THEME_STORAGE_KEY, name);
}

export function resolveInitialCliplyTheme(): CliplyThemeTokens {
  return getCliplyTheme(getStoredCliplyThemeName());
}

function rgbaOfHex(hex: string, alpha: number, fallback: string) {
  const rgb = hexToRgb(hex);
  if (!rgb) return fallback;
  return `rgb(${rgb.r} ${rgb.g} ${rgb.b} / ${alpha})`;
}

export function cssVarsFromCliplyTheme(theme: CliplyThemeTokens): Record<string, string> {
  const dark = isDarkTheme(theme);
  const glassWindow = rgbaOfHex(theme.windowBg, dark ? 0.44 : 0.34, theme.windowBg);
  const glassChrome = rgbaOfHex(theme.panelBg, dark ? 0.68 : 0.56, theme.panelBg);
  const glassPane = rgbaOfHex(theme.panelBg, dark ? 0.56 : 0.36, theme.panelBg);
  const glassPaneStrong = rgbaOfHex(theme.appBg, dark ? 0.68 : 0.48, theme.appBg);
  const glassCard = rgbaOfHex(theme.cardBg, dark ? 0.76 : 0.62, theme.cardBg);
  const glassSurface = rgbaOfHex(theme.panelBg, dark ? 0.74 : 0.66, theme.panelBg);
  const glassControl = rgbaOfHex(theme.inputBg, dark ? 0.8 : 0.74, theme.inputBg);

  return {
    "--cliply-primary": theme.primary,
    "--cliply-primary-hover": theme.primaryHover,
    "--cliply-primary-active": theme.primaryActive,
    "--cliply-primary-soft": theme.primarySoft,
    "--cliply-primary-border": theme.primaryBorder,
    "--cliply-primary-border-selected": theme.primaryBorderSelected ?? theme.primaryBorder,
    "--cliply-primary-text": theme.primaryText,
    "--cliply-primary-action-text": theme.primaryText,
    "--cliply-accent-on-soft": theme.primaryOnSoft ?? theme.primaryHover,

    "--cliply-app-bg": theme.appBg,
    "--cliply-window-bg": theme.windowBg,
    "--cliply-panel-bg": theme.panelBg,
    "--cliply-card-bg": theme.cardBg,
    "--cliply-input-bg": theme.inputBg,
    "--cliply-muted-bg": theme.mutedBg,

    "--cliply-canvas": theme.windowBg,
    "--cliply-surface": theme.appBg,
    "--cliply-surface-raised": theme.cardBg,
    "--cliply-surface-subtle": theme.panelBg,
    "--cliply-code-bg": theme.codeBg ?? (dark ? "#0C0C0E" : "#FAFAFA"),

    "--cliply-row-hover": dark
      ? rgbaOfHex(theme.text, 0.055, "rgb(255 255 255 / 0.055)")
      : rgbaOfHex(theme.cardBg, 0.56, "rgb(255 255 255 / 0.56)"),
    "--cliply-row-selected": dark
      ? rgbaOfHex(theme.text, 0.095, "rgb(255 255 255 / 0.095)")
      : rgbaOfHex(theme.cardBg, 0.78, "rgb(255 255 255 / 0.78)"),
    "--cliply-row-divider": dark ? "rgb(255 255 255 / 0.075)" : "rgb(24 24 27 / 0.085)",

    "--cliply-border": theme.border,
    "--cliply-border-strong": theme.borderStrong,
    "--cliply-divider": theme.divider,
    "--cliply-focus-border": theme.focusBorder ?? theme.primary,
    "--cliply-focus-ring": theme.focusRing,

    "--cliply-text": theme.text,
    "--cliply-text-secondary": theme.textSecondary,
    "--cliply-muted": theme.muted,
    "--cliply-placeholder": theme.placeholder,
    "--cliply-disabled-text": theme.disabledText,

    "--cliply-success": theme.success,
    "--cliply-success-soft": theme.successSoft,
    "--cliply-warning": theme.warning,
    "--cliply-warning-soft": theme.warningSoft,
    "--cliply-danger": theme.danger,
    "--cliply-danger-soft": theme.dangerSoft,
    "--cliply-info": theme.info,
    "--cliply-info-soft": theme.infoSoft,

    "--cliply-shadow-window": theme.shadowWindow,
    "--cliply-shadow-panel": theme.shadowPanel,
    "--cliply-shadow-card-hover": theme.shadowCardHover,
    "--cliply-shadow-selected": theme.shadowSelected,

    "--cliply-glass-window": glassWindow,
    "--cliply-glass-chrome": glassChrome,
    "--cliply-glass-pane": glassPane,
    "--cliply-glass-pane-strong": glassPaneStrong,
    "--cliply-glass-card": glassCard,
    "--cliply-glass-surface": glassSurface,
    "--cliply-glass-control": glassControl,
    "--cliply-glass-edge": dark ? "rgb(255 255 255 / 0.08)" : "rgb(255 255 255 / 0.76)",
    "--cliply-solid-fallback": theme.appBg,

    // Backward-compatible variables used by components & tests
    "--cliply-bg": theme.appBg,
    "--cliply-bg-soft": theme.windowBg,
    "--cliply-panel": theme.panelBg,
    "--cliply-panel-strong": theme.cardBg,
    "--cliply-card": theme.cardBg,
    "--cliply-card-solid": theme.cardBg,
    "--cliply-border-soft": theme.divider,
    "--cliply-disabled": theme.disabledText,
    "--cliply-accent": theme.primary,
    "--cliply-accent-strong": theme.primary,
    "--cliply-accent-dark": theme.primaryHover,
    "--cliply-accent-50": theme.primarySoft,
    "--cliply-accent-100": theme.primarySoft,
    "--cliply-accent-soft": theme.primarySoft,
    "--cliply-accent-border": theme.primaryBorder,
    "--cliply-accent-border-selected": theme.primaryBorderSelected ?? theme.primaryBorder,
    "--cliply-body-text": theme.bodyText ?? theme.text,
    "--cliply-faint": theme.textSecondary,
    "--cliply-shadow": theme.shadowWindow,
    "--cliply-shadow-card": theme.shadowPanel,
  };
}

export function applyCliplyTheme(nameOrTheme: CliplyThemeName | CliplyThemeTokens): void {
  if (typeof document === "undefined") return;

  const theme = typeof nameOrTheme === "string" ? getCliplyTheme(nameOrTheme) : nameOrTheme;
  const mode: CliplyResolvedThemeMode = isDarkTheme(theme) ? "dark" : "light";
  const root = document.documentElement;
  const vars = cssVarsFromCliplyTheme(theme);

  const isCacheValid =
    lastAppliedVars !== null &&
    lastAppliedThemeMeta?.name === theme.name &&
    lastAppliedThemeMeta.mode === mode &&
    root.dataset.cliplyTheme === theme.name &&
    root.dataset.theme === mode &&
    root.style.getPropertyValue("--cliply-primary") === vars["--cliply-primary"] &&
    Object.keys(vars).every((key) => lastAppliedVars![key] === vars[key]);

  if (isCacheValid) {
    return;
  }

  if (lastAppliedVars !== null) {
    suppressThemeTransitions(root);
  }

  for (const [key, value] of Object.entries(vars)) {
    if (!lastAppliedVars || lastAppliedVars[key] !== value) {
      root.style.setProperty(key, value);
    }
  }

  root.dataset.cliplyTheme = theme.name;
  root.dataset.theme = mode;
  root.style.colorScheme = mode;
  lastAppliedVars = vars;
  lastAppliedThemeMeta = { name: theme.name, mode };
}

function suppressThemeTransitions(root: HTMLElement) {
  if (typeof window === "undefined") {
    return;
  }

  root.classList.add("cliply-theme-applying");
  if (themeTransitionResetTimer !== undefined) {
    window.clearTimeout(themeTransitionResetTimer);
  }

  themeTransitionResetTimer = window.setTimeout(() => {
    root.classList.remove("cliply-theme-applying");
    themeTransitionResetTimer = undefined;
  }, 120);
}

export function setCliplyTheme(name: CliplyThemeName): CliplyThemeTokens {
  const theme = getCliplyTheme(name);
  storeCliplyThemeName(name);
  applyCliplyTheme(theme);
  return theme;
}

export function initializeCliplyTheme(): CliplyThemeTokens {
  const theme = resolveInitialCliplyTheme();
  applyCliplyTheme(theme);
  return theme;
}

export function previewCliplyTheme(name: CliplyThemeName): CliplyThemeTokens {
  const theme = getCliplyTheme(name);
  applyCliplyTheme(theme);
  return theme;
}

export function restoreStoredCliplyTheme(): CliplyThemeTokens {
  const theme = resolveInitialCliplyTheme();
  applyCliplyTheme(theme);
  return theme;
}

function normalizeHexColor(value?: string | null) {
  if (!value) {
    return null;
  }

  const trimmed = value.trim();
  const shortMatch = /^#([0-9a-f]{3})$/i.exec(trimmed);
  if (shortMatch) {
    const [r, g, b] = shortMatch[1].split("");
    return `#${r}${r}${g}${g}${b}${b}`.toUpperCase();
  }

  return /^#[0-9a-f]{6}$/i.test(trimmed) ? trimmed.toUpperCase() : null;
}

function readAutoThemeSourceColor(
  source: CliplyAutoThemeSource,
  colorSources?: CliplyAutoThemeColorSources | null,
) {
  const sourceColor =
    source === "system-accent" ? normalizeHexColor(colorSources?.systemAccent) : null;
  if (sourceColor) {
    return sourceColor;
  }

  if (typeof window !== "undefined") {
    const key = "cliply.autoTheme.mockSystemAccentColor";
    const mockColor = normalizeHexColor(window.localStorage.getItem(key));
    if (mockColor) {
      return mockColor;
    }
  }

  return AUTO_THEME_FALLBACK_COLORS[source];
}

function createDarkThemeTokens(theme: CliplyThemeTokens): CliplyThemeTokens {
  const surfaces = theme.darkSurface ?? T3_DARK_NEUTRALS;
  const darkAccent = surfaces.primary ?? normalizeDefaultDarkAccent(theme.primary);
  const rgb = hexToRgb(darkAccent) ?? { r: 52, g: 107, b: 241 };
  const primaryText = surfaces.primaryText ?? readableTextForAccent(darkAccent);

  return {
    ...theme,
    primary: darkAccent,
    primaryHover: surfaces.primaryHover ?? mixHex(darkAccent, "#FFFFFF", 0.1),
    primaryActive: surfaces.primaryActive ?? mixHex(darkAccent, "#000000", 0.12),
    primarySoft: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.15)`,
    primaryBorder: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.44)`,
    primaryBorderSelected: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.62)`,
    primaryText,
    primaryOnSoft: surfaces.primaryOnSoft ?? normalizeReadableDarkText(darkAccent, surfaces.cardBg),
    swatch: darkAccent,
    appBg: surfaces.appBg,
    windowBg: surfaces.windowBg,
    panelBg: surfaces.panelBg,
    cardBg: surfaces.cardBg,
    inputBg: surfaces.inputBg,
    mutedBg: surfaces.mutedBg,
    codeBg: surfaces.codeBg,
    border: surfaces.border,
    borderStrong: surfaces.borderStrong,
    divider: surfaces.divider,
    text: surfaces.text,
    bodyText: surfaces.bodyText,
    textSecondary: surfaces.textSecondary,
    muted: surfaces.muted,
    placeholder: surfaces.placeholder,
    disabledText: surfaces.disabledText,
    focusBorder: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.65)`,
    focusRing: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.18)`,
    success: "#34D399",
    successSoft: "rgba(16, 185, 129, 0.14)",
    warning: "#FBBF24",
    warningSoft: "rgba(245, 158, 11, 0.15)",
    danger: "#F87171",
    dangerSoft: "rgba(239, 68, 68, 0.16)",
    info: "#60A5FA",
    infoSoft: "rgba(59, 130, 246, 0.16)",
    shadowWindow: "0 24px 64px -16px rgba(0, 0, 0, 0.72), 0 2px 8px rgba(0, 0, 0, 0.42)",
    shadowPanel: "0 1px 2px rgba(0, 0, 0, 0.36)",
    shadowCardHover: "0 1px 3px rgba(0, 0, 0, 0.4)",
    shadowSelected: "0 1px 2px rgba(0, 0, 0, 0.35)",
  };
}

function withDarkAccent(theme: CliplyThemeTokens, accent: string): CliplyThemeTokens {
  const darkAccent = normalizeDefaultDarkAccent(accent);
  const rgb = hexToRgb(darkAccent);
  if (!rgb) {
    return theme;
  }

  return {
    ...theme,
    primary: darkAccent,
    primaryHover: mixHex(darkAccent, "#FFFFFF", 0.1),
    primaryActive: mixHex(darkAccent, "#000000", 0.12),
    primarySoft: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.15)`,
    primaryBorder: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.44)`,
    primaryBorderSelected: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.62)`,
    primaryText: readableTextForAccent(darkAccent),
    primaryOnSoft: normalizeReadableDarkText(darkAccent, theme.cardBg),
    focusBorder: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.65)`,
    focusRing: `rgba(${rgb.r}, ${rgb.g}, ${rgb.b}, 0.18)`,
    shadowSelected: `0 1px 2px rgba(0, 0, 0, 0.35)`,
    swatch: darkAccent,
  };
}

function wcagLuminance(rgb: { r: number; g: number; b: number }) {
  const channel = (value: number) => {
    const c = value / 255;
    return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
  };
  return (
    0.2126 * channel(rgb.r) + 0.7152 * channel(rgb.g) + 0.0722 * channel(rgb.b)
  );
}

function contrastRatio(a: string, b: string) {
  const rgbA = hexToRgb(a);
  const rgbB = hexToRgb(b);
  if (!rgbA || !rgbB) {
    return 1;
  }
  const lumA = wcagLuminance(rgbA);
  const lumB = wcagLuminance(rgbB);
  return (Math.max(lumA, lumB) + 0.05) / (Math.min(lumA, lumB) + 0.05);
}

const DARK_SURFACE_REFERENCE = "#18181B";

function normalizeDefaultDarkAccent(accent: string) {
  const normalized = normalizeHexColor(accent);
  if (!normalized) {
    return "#346BF1";
  }

  if (contrastRatio(normalized, DARK_SURFACE_REFERENCE) >= 4.5) {
    return normalized;
  }
  for (let amount = 0.04; amount <= 0.9; amount += 0.04) {
    const candidate = mixHex(normalized, "#FFFFFF", amount);
    if (contrastRatio(candidate, DARK_SURFACE_REFERENCE) >= 4.5) {
      return candidate;
    }
  }
  return mixHex(normalized, "#FFFFFF", 0.9);
}

function normalizeReadableDarkText(accent: string, surface: string) {
  const normalized = normalizeHexColor(accent);
  if (!normalized) return "#93C5FD";
  if (contrastRatio(normalized, surface) >= 4.8) {
    return normalized;
  }
  for (let amount = 0.08; amount <= 0.85; amount += 0.06) {
    const candidate = mixHex(normalized, "#FFFFFF", amount);
    if (contrastRatio(candidate, surface) >= 4.8) {
      return candidate;
    }
  }
  return mixHex(normalized, "#FFFFFF", 0.85);
}

function isDarkTheme(theme: CliplyThemeTokens) {
  const rgb = hexToRgb(theme.windowBg);
  if (!rgb) {
    return false;
  }
  return relativeLuminance(rgb) < 0.24;
}

function adjustAutoThemeColor(
  color: string,
  intensity: CliplyAutoThemeIntensity,
) {
  const safeColor = clampAccentLuminance(color);
  if (intensity === "soft") {
    return mixHex(safeColor, "#FFFFFF", 0.18);
  }
  if (intensity === "vivid") {
    return saturateHex(mixHex(safeColor, "#000000", 0.04), 0.18);
  }
  return safeColor;
}

function clampAccentLuminance(hex: string) {
  const rgb = hexToRgb(hex);
  if (!rgb) {
    return AUTO_THEME_FALLBACK_COLORS["system-accent"];
  }

  const luminance = relativeLuminance(rgb);
  if (luminance < 0.18) {
    return mixHex(hex, "#FFFFFF", 0.26);
  }
  if (luminance > 0.78) {
    return mixHex(hex, "#000000", 0.28);
  }
  return normalizeHexColor(hex) ?? AUTO_THEME_FALLBACK_COLORS["system-accent"];
}

function saturateHex(hex: string, amount: number) {
  const rgb = hexToRgb(hex);
  if (!rgb) {
    return hex;
  }

  const average = (rgb.r + rgb.g + rgb.b) / 3;
  const channel = (value: number) =>
    clampChannel(Math.round(value + (value - average) * amount))
      .toString(16)
      .padStart(2, "0");

  return `#${channel(rgb.r)}${channel(rgb.g)}${channel(rgb.b)}`.toUpperCase();
}

function hexToRgb(hex: string) {
  const normalized = normalizeHexColor(hex);
  if (!normalized) {
    return null;
  }

  return {
    r: Number.parseInt(normalized.slice(1, 3), 16),
    g: Number.parseInt(normalized.slice(3, 5), 16),
    b: Number.parseInt(normalized.slice(5, 7), 16),
  };
}

function mixHex(from: string, to: string, amount: number) {
  const fromRgb = hexToRgb(from);
  const toRgb = hexToRgb(to);
  if (!fromRgb || !toRgb) {
    return from;
  }

  const mixChannel = (start: number, end: number) =>
    Math.round(start + (end - start) * amount)
      .toString(16)
      .padStart(2, "0");

  return `#${mixChannel(fromRgb.r, toRgb.r)}${mixChannel(fromRgb.g, toRgb.g)}${mixChannel(
    fromRgb.b,
    toRgb.b,
  )}`.toUpperCase();
}

function readableTextForAccent(accent: string) {
  const lightContrast = contrastRatio(accent, "#FFFFFF");
  const darkContrast = contrastRatio(accent, "#121316");
  return lightContrast >= darkContrast ? "#FFFFFF" : "#121316";
}

function readableAccentOnLightSurface(accent: string) {
  if (contrastRatio(accent, "#FFFFFF") >= 4.5) {
    return accent;
  }

  for (let amount = 0.04; amount <= 0.8; amount += 0.04) {
    const candidate = mixHex(accent, "#000000", amount);
    if (contrastRatio(candidate, "#FFFFFF") >= 4.5) {
      return candidate;
    }
  }

  return mixHex(accent, "#000000", 0.8);
}

function relativeLuminance(rgb: { r: number; g: number; b: number }) {
  return (0.2126 * rgb.r + 0.7152 * rgb.g + 0.0722 * rgb.b) / 255;
}

function clampChannel(value: number) {
  return Math.min(255, Math.max(0, value));
}
