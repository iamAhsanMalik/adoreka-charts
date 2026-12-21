import fs from "node:fs";
import http from "node:http";
import path from "node:path";

const rootDir = path.resolve(process.env.PLAYWRIGHT_STATIC_DIR || ".");
const port = Number(process.env.PORT || 8080);
const host = process.env.HOST || "127.0.0.1";

const MIME_TYPES = {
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
};

const indexPath = path.join(rootDir, "index.html");
if (!fs.existsSync(indexPath)) {
  console.error(`Static root missing index.html: ${indexPath}`);
  process.exit(1);
}

function sendFile(res, filePath) {
  const ext = path.extname(filePath).toLowerCase();
  const contentType = MIME_TYPES[ext] || "application/octet-stream";
  res.writeHead(200, {
    "Content-Type": contentType,
    "Cache-Control": "no-cache",
  });
  const stream = fs.createReadStream(filePath);
  stream.on('error', () => { if (!res.headersSent) res.writeHead(500, { 'Content-Type': 'text/plain' }); res.end('Internal server error'); });
  stream.pipe(res);
}

const server = http.createServer((req, res) => {
  const urlPath = (req.url || "/").split("?")[0];
  let decodedPath = "/";
  try {
    decodedPath = decodeURIComponent(urlPath);
  } catch {
    res.writeHead(400);
    res.end("Bad Request");
    return;
  }

  const relativePath = decodedPath.replace(/^\/+/, "");
  const candidate = path.resolve(rootDir, relativePath);

  if (candidate !== rootDir && !candidate.startsWith(rootDir + path.sep)) {
    res.writeHead(403);
    res.end("Forbidden");
    return;
  }

  if (fs.existsSync(candidate) && fs.statSync(candidate).isFile()) {
    sendFile(res, candidate);
    return;
  }

  const nestedIndex = path.join(candidate, "index.html");
  if (fs.existsSync(nestedIndex) && fs.statSync(nestedIndex).isFile()) {
    sendFile(res, nestedIndex);
    return;
  }

  if (!path.extname(decodedPath)) {
    sendFile(res, indexPath);
    return;
  }

  res.writeHead(404);
  res.end("Not Found");
});

server.listen(port, host, () => {
  console.log(`Serving ${rootDir} on http://${host}:${port}`);
});

server.on("error", (err) => {
  console.error(err);
  process.exit(1);
});
