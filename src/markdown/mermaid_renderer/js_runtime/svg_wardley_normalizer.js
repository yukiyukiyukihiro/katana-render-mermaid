const KATANA_WARDLEY_BACKGROUND_RESOLVERS = [
  katanaWardleyLightBackground,
  katanaWardleyDarkBackground,
];

function katanaNormalizeWardleySvg(svg, request) {
  if (/^<svg\b[^>]*\saria-roledescription="wardley"/.test(svg)) {
    return katanaWardleyComponentFonts(svg);
  }
  return katanaIsWardleySvg(svg) ? katanaNormalizeWardleyBackground(svg, request) : svg;
}

function katanaWardleyComponentFonts(svg) {
  // 公式の通常ラベルは表示ページのUI書体を継承する。単独のSVGでも和文の代替候補を維持する。
  if (/<[^>]*\bfont(?:-family)?\s*[:=]/i.test(svg)) return svg;
  const styles = svg.match(/<style\b[^>]*>[\s\S]*?<\/style\s*>/gi) || [];
  if (styles.some((style) => /\bfont(?:-family)?\s*:/i.test(style))) return svg;
  const family = "system-ui, '.Hiragino Kaku Gothic Interface', 'Segoe UI', sans-serif";
  return svg.replace(/<text\b[^>]*>/g, (tag) => {
    if (!tag.includes(' class="wardley-node-label"') || !tag.includes(' font-weight="normal"')) {
      return tag;
    }
    return katanaEnsureSvgAttr(tag, "font-family", family);
  });
}

function katanaIsWardleySvg(svg) {
  return svg.includes('aria-roledescription="wardley-beta"');
}

function katanaNormalizeWardleyBackground(svg, request) {
  return svg.replace(
    /<rect class="wardley-background"([^>]*)\sfill="[^"]*"/g,
    `<rect class="wardley-background"$1 fill="${katanaWardleyBackground(request)}"`,
  );
}

function katanaWardleyBackground(request) {
  return KATANA_WARDLEY_BACKGROUND_RESOLVERS[Number(request.theme === "dark")](request);
}

function katanaWardleyLightBackground(request) {
  return request.background || "transparent";
}

function katanaWardleyDarkBackground(_request) {
  return "#333333";
}
