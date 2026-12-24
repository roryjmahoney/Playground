/* Playground Board AI Web Worker Bootstrap (compiled WASM loaded lazily) */
"use strict";

var workerReady = false;
var workerFailed = false;
var initPromise = null;

function ensureInitialized() {
  if (workerReady) return Promise.resolve();
  if (workerFailed) return Promise.reject(new Error("AI worker failed to initialize"));
  if (initPromise) return initPromise;

  initPromise = (function () {
    try {
      importScripts("./ai_worker.js");
      return wasm_bindgen("./ai_worker_bg.wasm").then(function () {
        workerReady = true;
      });
    } catch (err) {
      workerFailed = true;
      return Promise.reject(err);
    }
  })();

  return initPromise;
}

self.onmessage = function (ev) {
  var req = ev.data;
  if (!req || typeof req.request_id !== "number") return;

  if (req.type === "warmup") {
    ensureInitialized()
      .then(function () {
        self.postMessage({ request_id: req.request_id, type: "ready" });
      })
      .catch(function (err) {
        self.postMessage({
          request_id: req.request_id,
          type: "error",
          error: String(err),
        });
      });
    return;
  }

  ensureInitialized()
    .then(function () {
      var raw = wasm_bindgen.compute_board_move(
        String(req.game_id || ""),
        String(req.state_json || ""),
        String(req.difficulty || "normal"),
        Number(req.seed || 1)
      );
      var parsed = JSON.parse(raw);
      parsed.request_id = req.request_id;
      parsed.type = parsed.error ? "error" : "result";
      self.postMessage(parsed);
    })
    .catch(function (err) {
      self.postMessage({
        request_id: req.request_id,
        type: "error",
        error: String(err),
      });
    });
};
