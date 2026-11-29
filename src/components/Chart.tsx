import { useEffect, useRef } from "react";
import * as echarts from "echarts/core";
import { BarChart, LineChart } from "echarts/charts";
import { GridComponent, LegendComponent, MarkLineComponent, TooltipComponent } from "echarts/components";
import { CanvasRenderer } from "echarts/renderers";

echarts.use([BarChart, LineChart, GridComponent, LegendComponent, MarkLineComponent, TooltipComponent, CanvasRenderer]);

export type Option = echarts.EChartsCoreOption;

/** Estilo común: ejes y rejilla discretos, texto en tintas de texto (no en el color de la serie). */
export const base = {
  backgroundColor: "transparent",
  textStyle: { color: "#9aa5b1", fontFamily: "Segoe UI, system-ui, sans-serif" },
  tooltip: {
    backgroundColor: "#1c232c",
    borderColor: "#2a313c",
    textStyle: { color: "#e6edf3" },
  },
  grid: { left: 8, right: 16, top: 36, bottom: 8, containLabel: true },
};

export const axis = {
  axisLine: { lineStyle: { color: "#2a313c" } },
  axisTick: { show: false },
  axisLabel: { color: "#9aa5b1" },
  splitLine: { lineStyle: { color: "#20262f" } },
};

export function Chart({ option, height = 280, label }: { option: Option; height?: number; label: string }) {
  const ref = useRef<HTMLDivElement>(null);
  const chart = useRef<echarts.ECharts | null>(null);

  useEffect(() => {
    if (!ref.current) return;
    chart.current = echarts.init(ref.current, undefined, { renderer: "canvas" });
    const ro = new ResizeObserver(() => chart.current?.resize());
    ro.observe(ref.current);
    return () => { ro.disconnect(); chart.current?.dispose(); };
  }, []);

  useEffect(() => { chart.current?.setOption(option, true); }, [option]);

  return <div ref={ref} style={{ height, width: "100%" }} role="img" aria-label={label} />;
}
