import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
createServer(async (req, res) => {
  const file = ["/deployment.json", "/scenarios.json"].includes(req.url)
    ? req.url.slice(1) : "index.html";
  try {
    const body = await readFile(new URL(file, import.meta.url));
    res.writeHead(200, { "content-type": file.endsWith(".json") ? "application/json" : "text/html" });
    res.end(body);
  } catch { res.writeHead(404); res.end("not found"); }
}).listen(8080, "127.0.0.1", () => console.log("http://127.0.0.1:8080"));
