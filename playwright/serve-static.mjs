import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const rootDir = fs.realpathSync(path.resolve(process.env.PLAYWRIGHT_STATIC_DIR || "."));
const port = Number(process.env.PORT || 8080);
const host = process.env.HOST || "127.0.0.1";

const MIME_TYPES = Object.freeze({
  ".css": "text/css; charset=utf-8",
  ".gif": "image/gif",
  ".html": "text/html; charset=utf-8",
  ".ico": "image/x-icon",
  ".jpeg": "image/jpeg",
  ".jpg": "image/jpeg",
  ".js": "application/javascript; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".ttf": "font/ttf",
  ".txt": "text/plain; charset=utf-8",
  ".wasm": "application/wasm",
  ".webp": "image/webp",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
});

/**
 * Preload regular static files under `rootDir` into an in-memory map at startup
 * so request handlers never perform dynamic filesystem access on untrusted URLs.
 */
function buildAssetMap(baseDir) {
  const assets = new Map();
  const walk = (dir, relPrefix) => {
    for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
      const fullPath = path.join(dir, entry.name);
      const relPath = relPrefix ? `${relPrefix}/${entry.name}` : entry.name;
      if (entry.isDirectory()) {
        walk(fullPath, relPath);
      } else if (entry.isFile()) {
        const ext = path.extname(entry.name).toLowerCase();
        const contentType = Object.hasOwn(MIME_TYPES, ext)
          ? MIME_TYPES[ext]
          : "application/octet-stream";
        const body = fs.readFileSync(fullPath);
        assets.set(`/${relPath}`, { body, contentType });
      }
    }
  };
  walk(baseDir, "");
  return assets;
}

const assets = buildAssetMap(rootDir);
const indexAsset = assets.get("/index.html");
if (!indexAsset) {
  console.error(`Static root missing index.html: ${path.join(rootDir, "index.html")}`);
  process.exit(1);
}

function sendAsset(res, asset, headOnly) {
  res.writeHead(200, {
    "Content-Type": asset.contentType,
    "Content-Length": asset.body.byteLength,
    "Cache-Control": "no-cache",
  });
  res.end(headOnly ? undefined : asset.body);
}

const server = http.createServer((req, res) => {
  if (req.method !== "GET" && req.method !== "HEAD") {
    res.writeHead(405, { "Content-Type": "text/plain; charset=utf-8" });
    res.end("Method Not Allowed");
    return;
  }

  const headOnly = req.method === "HEAD";
  const rawUrl = (req.url || "/").split("?")[0];
  let decodedPath = "/";
  try {
    decodedPath = decodeURIComponent(rawUrl);
  } catch {
    res.writeHead(400, { "Content-Type": "text/plain; charset=utf-8" });
    res.end("Bad Request");
    return;
  }

  if (decodedPath.includes("\0") || decodedPath.split(/[\\/]/).includes("..")) {
    res.writeHead(403, { "Content-Type": "text/plain; charset=utf-8" });
    res.end("Forbidden");
    return;
  }

  const normalized = path.posix.normalize(`/${decodedPath}`);
  if (normalized.includes("..")) {
    res.writeHead(403, { "Content-Type": "text/plain; charset=utf-8" });
    res.end("Forbidden");
    return;
  }

  const direct = assets.get(normalized);
  if (direct) {
    sendAsset(res, direct, headOnly);
    return;
  }

  const nestedKey = normalized.endsWith("/")
    ? `${normalized}index.html`
    : `${normalized}/index.html`;
  const nested = assets.get(nestedKey);
  if (nested) {
    sendAsset(res, nested, headOnly);
    return;
  }

  if (!path.posix.extname(normalized)) {
    sendAsset(res, indexAsset, headOnly);
    return;
  }

  res.writeHead(404, { "Content-Type": "text/plain; charset=utf-8" });
  res.end("Not Found");
});

server.listen(port, host, () => {
  console.log(`Serving ${rootDir} (${assets.size} preloaded assets) on http://${host}:${port}`);
});

server.on("error", (err) => {
  console.error(err);
  process.exit(1);
});
