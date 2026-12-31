"use strict";

// Keep parsing off the PTY rendering thread. All grammars ship with the app.
importScripts("/vendor/highlight.min.js", "/vendor/markdown-it.min.js");
const languages = new Map(Object.entries({
  h: "c", hpp: "cpp", cs: "csharp", csx: "csharp", m: "objectivec", kt: "kotlin",
  tsx: "typescript", mts: "typescript", cts: "typescript", jsx: "javascript", cjs: "javascript",
  mjs: "javascript", vue: "xml", svelte: "xml", svg: "xml", jsonc: "json", toml: "ini",
  zsh: "bash", ps1: "powershell", psm1: "powershell", yml: "yaml", mdx: "markdown",
  pyw: "python", env: "ini", gitignore: "plaintext", patch: "diff",
}));

function highlight(text, hint) {
  const language = languages.get(hint) || hint;
  if (!language || !hljs.getLanguage(language)) return "";
  return hljs.highlight(text, { language, ignoreIllegals: true }).value;
}

const md = markdownit({ html: false, highlight });
// Never let a README make network requests or navigate the embedded WebView.
md.renderer.rules.image = (tokens, i) => {
  const token = tokens[i];
  const alt = md.utils.escapeHtml(token.content);
  const path = md.utils.escapeHtml(token.attrGet("src") || "");
  return `<img alt="${alt}" data-path="${path}" loading="lazy">`;
};
md.renderer.rules.link_open = (tokens, i) => {
  const path = md.utils.escapeHtml(tokens[i].attrGet("href") || "");
  return `<a href="#" data-path="${path}">`;
};

const arrowGap = 10;

// Mermaid trims marked ends. For plain ends, measure from the shape outline,
// not its bounding box (notably when several branches leave a diamond).
const sides = { top: 0, right: 1, bottom: 2, left: 3 };
function shortenEnd(layout, id, point, next, side) {
  const box = layout.nodes.get(id);
  const { views, pads } = layout.flow;
  const view = views.get(id);
  const horizontal = side === "left" || side === "right";
  const axis = horizontal ? "x" : "y";
  const sign = side === "top" || side === "left" ? -1 : 1;
  let inset = 0;
  if (box && !view.group) {
    const across = horizontal ? point.y - box.y : point.x - box.x;
    inset = self.mermaidHandDrawn.shapeInset(view.shape, box.width, box.height, sides[side], across, pads);
  }
  const run = (next[axis] - point[axis]) * sign + inset;
  if (run < 2) return point;
  const offset = Math.min(arrowGap, run / 2) - inset;
  // Mermaid re-clips points within 0.5 px of the original box border.
  return { ...point, [axis]: point[axis] + sign * (Math.abs(offset) < 0.5 ? -0.5 : offset) };
}

const sketchGaps = {
  kind: "extension",
  id: "sketch-gaps",
  postLayout(scene, ctx) {
    if (!ctx.config.handDrawn || scene.diagram !== "flowchart") return scene;
    const { flow, edges } = scene.layout;
    for (const edge of flow.edges) {
      const route = edges.get(edge.id);
      if (!route || route.points.length < 2) continue;
      const { points, ports } = route;
      const last = points.length - 1;
      if (edge.start === "none") {
        points[0] = shortenEnd(scene.layout, edge.source, points[0], points[1], ports.source);
      }
      if (edge.end === "none") {
        points[last] = shortenEnd(scene.layout, edge.target, points[last], points[last - 1], ports.target);
      }
    }
    return scene;
  },
};

function sketchOptions(dark) {
  // Keep clearance in both directions, including LR charts with vertical siblings.
  const spacing = { nodeSpacing: 100, rankSpacing: 100 };
  const ink = dark ? "#b1c6dc" : "#495057";
  return {
    handDrawn: true, handDrawnSeed: 42, lineHops: true,
    fontFamily: '"Segoe Print", "Comic Sans MS", "Kaiti SC", KaiTi, STKaiti, "Microsoft YaHei", cursive',
    flowchart: { ...spacing, curve: "rounded", diagramPadding: 14, wrappingWidth: 220 },
    class: spacing, state: spacing, er: { ...spacing, nodeSpacing: 140 },
    themeVariables: {
      fontSize: "18px", mainBkg: dark ? "#1e3a5f" : "#d0ebff",
      nodeBorder: dark ? "#74c0fc" : "#1971c2", nodeTextColor: dark ? "#eef7ff" : "#143552",
      clusterBkg: dark ? "#142437" : "#edf7ff", clusterBorder: dark ? "#7296b8" : "#739dc2",
      lineColor: ink, arrowheadColor: ink, edgeLabelBackground: dark ? "#182638" : "#ffffff",
      arrowheadGap: arrowGap, circleArrowheadGap: arrowGap, crossArrowheadGap: arrowGap,
    },
  };
}

onmessage = async ({ data: { path, text, preview, diagram, theme, handDrawn } }) => {
  try {
    if (diagram !== undefined) {
      if (!self.mermaid) {
        importScripts("/vendor/mermaid.min.js", "/vendor/mermaid-hand-drawn.min.js");
        await self.mermaid.registerPlugins([self.mermaidHandDrawn.handDrawn, sketchGaps]);
      }
      self.mermaid.initialize({
        startOnLoad: false, securityLevel: "strict", maxEdges: 500,
        theme: theme === "dark" ? "dark" : "default",
        ...(handDrawn ? sketchOptions(theme === "dark") : { fontFamily: 'Arial, "Microsoft YaHei", sans-serif' }),
      });
      const { svg, width } = await self.mermaid.render("diagram", diagram);
      // Use an inert image rather than inserting document-provided SVG into the WebView.
      postMessage({ width, src: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}` });
      return;
    }
    const hint = path.split("/").pop().split(".").pop().toLowerCase();
    const html = preview ? md.render(text) : highlight(text, hint);
    postMessage({ html });
  } catch {
    postMessage({ error: "render" });
  }
};
