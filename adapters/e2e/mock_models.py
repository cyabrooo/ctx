"""Scripted stand-ins for the model servers: the agents are real, only the model is played."""
import http.server
import json
import threading


def anthropic(i, item):
    if "text" in item:
        block, stop = {"type": "text", "text": item["text"]}, "end_turn"
        delta = {"type": "text_delta", "text": item["text"]}
        start = {"type": "text", "text": ""}
    else:
        block, stop = item, "tool_use"
        delta = {"type": "input_json_delta", "partial_json": json.dumps(item["args"])}
        start = {"type": "tool_use", "id": f"toolu_{i}", "name": item["tool"], "input": {}}
    usage = {"input_tokens": 1, "output_tokens": 1, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}
    message = {"id": f"msg_{i}", "type": "message", "role": "assistant", "model": "mock", "content": [],
               "stop_reason": None, "stop_sequence": None, "usage": usage}
    return [
        {"type": "message_start", "message": message},
        {"type": "content_block_start", "index": 0, "content_block": start},
        {"type": "content_block_delta", "index": 0, "delta": delta},
        {"type": "content_block_stop", "index": 0},
        {"type": "message_delta", "delta": {"stop_reason": stop, "stop_sequence": None}, "usage": {"output_tokens": 1}},
        {"type": "message_stop"},
    ]


def openai(i, item):
    if "text" in item:
        out = {"type": "message", "role": "assistant", "id": f"m{i}",
               "content": [{"type": "output_text", "text": item["text"]}]}
    else:
        out = {"type": "function_call", "id": f"f{i}", "call_id": f"c{i}", "name": item["tool"],
               "arguments": json.dumps(item["args"])}
        if "namespace" in item:
            out["namespace"] = item["namespace"]
    usage = {"input_tokens": 1, "input_tokens_details": None, "output_tokens": 1, "output_tokens_details": None,
             "total_tokens": 2}
    return [
        {"type": "response.created", "response": {"id": f"r{i}"}},
        {"type": "response.output_item.done", "item": out},
        {"type": "response.completed", "response": {"id": f"r{i}", "usage": usage}},
    ]


class Server:
    """Plays `script`, repeats the last entry, and keeps every request body."""

    def __init__(self, kind, script):
        self.requests = []
        outer = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def log_message(self, *_):
                pass

            def do_GET(self):
                self.reply(b'{"data": [], "models": []}', "application/json")

            def do_POST(self):
                body = json.loads(self.rfile.read(int(self.headers["content-length"])))
                i = len(outer.requests)
                outer.requests.append(body)
                events = kind(i, script[min(i, len(script) - 1)])
                text = "".join(f"event: {e['type']}\ndata: {json.dumps(e)}\n\n" for e in events)
                self.reply(text.encode(), "text/event-stream")

            def reply(self, data, kind):
                self.send_response(200)
                self.send_header("content-type", kind)
                self.send_header("content-length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        self.http = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.url = f"http://127.0.0.1:{self.http.server_port}"
        threading.Thread(target=self.http.serve_forever, daemon=True).start()
