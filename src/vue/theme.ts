import type { GlobalThemeOverrides } from "naive-ui";

export const naiveThemeOverrides: GlobalThemeOverrides = {
  common: {
    fontFamily: "Inter, Segoe UI, Microsoft YaHei, system-ui, -apple-system, BlinkMacSystemFont, sans-serif",
    fontSize: "14px",
    borderRadius: "8px",
    borderRadiusSmall: "6px",
    primaryColor: "#0f62fe",
    primaryColorHover: "#0043ce",
    primaryColorPressed: "#002d9c",
    primaryColorSuppl: "#78a9ff",
    infoColor: "#0f62fe",
    successColor: "#2563eb",
    successColorHover: "#1d4ed8",
    successColorPressed: "#1e40af",
    successColorSuppl: "#93c5fd",
    warningColor: "#b28600",
    errorColor: "#da1e28",
    textColorBase: "#1f2937",
    textColor1: "#1f2937",
    textColor2: "#475467",
    textColor3: "#667085",
    borderColor: "rgba(152, 162, 179, 0.34)"
  },
  Button: {
    borderRadiusTiny: "6px",
    borderRadiusSmall: "6px",
    borderRadiusMedium: "6px",
    borderRadiusLarge: "6px",
    fontWeight: "700",
    fontWeightStrong: "800"
  },
  Card: {
    borderRadius: "8px",
    paddingSmall: "12px",
    paddingMedium: "14px 16px",
    paddingLarge: "16px 18px",
    titleFontWeight: "800",
    boxShadow: "0 10px 28px rgba(16, 24, 40, 0.08)"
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
    fontWeightStrong: "800"
  }
};
