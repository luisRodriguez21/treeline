// Calcula carriles (columnas) para dibujar el grafo de commits.
// Cada carril, una vez asignado a un commit esperado, se queda en su columna
// hasta que ese commit aparece; así las líneas nunca se cruzan de columna a mitad.
import type { Commit } from "./api";

export interface GraphEdge {
  fromRow: number;
  fromCol: number;
  lane: number; // columna por la que baja la línea
  toRow: number; // -1 si el padre no está cargado
  toCol: number;
  color: number;
}

export interface GraphLayout {
  cols: number[]; // columna de cada fila
  colors: number[]; // color de cada fila
  edges: GraphEdge[];
  width: number; // número máximo de carriles
}

export function layoutGraph(commits: Commit[]): GraphLayout {
  const rowOf = new Map<string, number>();
  commits.forEach((c, i) => rowOf.set(c.sha, i));

  const lanes: (string | null)[] = [];
  const laneColor: number[] = [];
  let nextColor = 0;
  const cols: number[] = [];
  const colors: number[] = [];
  const pending: { fromRow: number; fromCol: number; lane: number; sha: string; color: number }[] = [];

  const freeLane = () => {
    const i = lanes.indexOf(null);
    return i === -1 ? lanes.length : i;
  };

  commits.forEach((c, row) => {
    let col = lanes.indexOf(c.sha);
    if (col === -1) {
      col = freeLane();
      lanes[col] = c.sha;
      laneColor[col] = nextColor++;
    }
    // Otros carriles que esperaban este mismo commit terminan aquí.
    for (let i = 0; i < lanes.length; i++) if (i !== col && lanes[i] === c.sha) lanes[i] = null;
    cols.push(col);
    colors.push(laneColor[col]);

    const [first, ...rest] = c.parents;
    if (first === undefined) {
      lanes[col] = null;
    } else {
      lanes[col] = first;
      pending.push({ fromRow: row, fromCol: col, lane: col, sha: first, color: laneColor[col] });
    }
    for (const p of rest) {
      let lane = lanes.indexOf(p);
      if (lane === -1) {
        lane = freeLane();
        lanes[lane] = p;
        laneColor[lane] = nextColor++;
      }
      pending.push({ fromRow: row, fromCol: col, lane, sha: p, color: laneColor[lane] });
    }
    while (lanes.length && lanes[lanes.length - 1] === null) lanes.pop();
  });

  const edges: GraphEdge[] = pending.map((e) => {
    const toRow = rowOf.get(e.sha) ?? -1;
    return { ...e, toRow, toCol: toRow >= 0 ? cols[toRow] : e.lane };
  });
  const width = Math.max(1, ...cols.map((c) => c + 1), ...edges.map((e) => e.lane + 1));
  return { cols, colors, edges, width };
}

export const PALETTE = ["#4f9cf9", "#f59e0b", "#22c55e", "#e05df0", "#ef4444", "#14b8a6", "#a78bfa", "#f97316"];
export const laneColor = (i: number) => PALETTE[i % PALETTE.length];

/** Ruta SVG de una arista con curvas suaves al cambiar de carril. */
export function edgePath(e: GraphEdge, rowH: number, colW: number, totalRows: number): string {
  const x = (c: number) => c * colW + colW / 2 + 4;
  const y = (r: number) => r * rowH + rowH / 2;
  const x0 = x(e.fromCol), y0 = y(e.fromRow), xl = x(e.lane);
  const x1 = x(e.toCol), y1 = e.toRow >= 0 ? y(e.toRow) : totalRows * rowH;
  const curve = (xa: number, ya: number, xb: number, yb: number) =>
    ` C${xa},${ya + rowH * 0.6} ${xb},${yb - rowH * 0.6} ${xb},${yb}`;
  let d = `M${x0},${y0}`;
  if (e.toRow === e.fromRow + 1) return d + (x0 === x1 ? ` L${x1},${y1}` : curve(x0, y0, x1, y1));
  if (xl !== x0) d += curve(x0, y0, xl, y(e.fromRow + 1));
  if (e.toRow >= 0 && x1 !== xl) {
    const ya = y(e.toRow - 1);
    d += ` L${xl},${ya}` + curve(xl, ya, x1, y1);
  } else {
    d += ` L${xl},${y1}`;
  }
  return d;
}
