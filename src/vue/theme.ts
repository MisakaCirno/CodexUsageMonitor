import type { GlobalThemeOverrides } from "naive-ui";

export const naiveThemeOverrides: GlobalThemeOverrides = {
  common: {
    fontFamily: "Inter, Segoe UI, Microsoft YaHei, system-ui, -apple-system, BlinkMacSystemFont, sans-serif",
    fontSize: "14px",
    borderRadius: "8px",
    borderRadiusSmall: "6px",
    primaryColor: "#2563eb",
    primaryColorHover: "#1d4ed8",
    primaryColorPressed: "#1e40af",
    primaryColorSuppl: "#93c5fd",
    infoColor: "#2563eb",
    successColor: "#16835a",
    successColorHover: "#117048",
    successColorPressed: "#0f5f3f",
    successColorSuppl: "#86d5b1",
    warningColor: "#b28600",
    errorColor: "#da1e28",
    textColorBase: "#1f2937",
    textColor1: "#1f2937",
    textColor2: "#475467",
    textColor3: "#667085",
    borderColor: "rgba(100, 116, 139, 0.28)"
  },
  Button: {
    borderRadiusTiny: "6px",
    borderRadiusSmall: "6px",
    borderRadiusMedium: "6px",
    borderRadiusLarge: "6px",
    fontWeight: "600",
    fontWeightStrong: "700"
  },
  Card: {
    borderRadius: "8px",
    paddingSmall: "12px",
    paddingMedium: "14px 16px",
    paddingLarge: "16px 18px",
    titleFontWeight: "700",
    titleFontSizeSmall: "14px",
    titleFontSizeMedium: "15px",
    titleFontSizeLarge: "16px",
    titleFontSizeHuge: "16px",
    titleTextColor: "#18212f",
    boxShadow: "0 1px 2px rgba(15, 23, 42, 0.04), 0 8px 24px rgba(15, 23, 42, 0.045)"
  },
  Input: {
    borderRadius: "6px"
  },
  InputNumber: {
    borderRadius: "6px"
  },
  Select: {
    peers: {
      InternalSelection: {
        borderRadius: "6px"
      }
    }
  },
  Tag: {
    borderRadius: "999px",
    fontWeightStrong: "700"
  },
  Empty: {
    textColor: "#687386",
    extraTextColor: "#8b95a5",
    iconColor: "#a7b0bf"
  },
  Alert: {
    borderRadius: "8px",
    titleFontWeight: "700",
    padding: "10px 12px"
  }
};
