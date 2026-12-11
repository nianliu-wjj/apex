import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));
const routes = {
  "/": ["index.html", "text/html; charset=utf-8"],
  "/reference.css": ["reference.css", "text/css; charset=utf-8"],
  "/reference.js": ["reference.js", "text/javascript; charset=utf-8"],
  "/cases.json": ["cases.json", "application/json; charset=utf-8"],
  "/vendor/vue.js": ["node_modules/vue/dist/vue.global.prod.js", "text/javascript; charset=utf-8"],
  "/vendor/naive.js": ["node_modules/naive-ui/dist/index.prod.js", "text/javascript; charset=utf-8"],
};
const port = Number(process.argv[2] || 18763);
const server = http.createServer((request, response) => {
  const route = routes[new URL(request.url, "http://127.0.0.1").pathname];
  if (!route) {
    response.writeHead(404);
    response.end("absent");
    return;
  }
  try {
    const bytes = fs.readFileSync(path.join(root, route[0]));
    response.writeHead(200, { "Content-Type": route[1], "Cache-Control": "no-store" });
    response.end(bytes);
  } catch (error) {
    response.writeHead(500);
    response.end(String(error));
  }
});
server.listen(port, "127.0.0.1", () => {
  console.log(JSON.stringify({ kind: "server-ready", url: `http://127.0.0.1:${port}`, pid: process.pid }));
});
for (const signal of ["SIGTERM", "SIGINT"]) process.on(signal, () => server.close());
