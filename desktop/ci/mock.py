"""Сервер с одним рейсом для проверки программы в CI."""
import json
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

F = dict(id="431367a5", callsign="ELY316", airline_icao="ELY", aircraft="B789", registration="4X-EDL", origin="LHR",
         destination="TLV", altitude_ft=1750, speed_kts=180, heading_deg=121, vertical_speed=-1152,
         updated_at="2026-12-21T22:48:15+02:00")


class H(BaseHTTPRequestHandler):
    def do_GET(self):
        b = json.dumps({"count": 1, "flights": [F]}).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def log_message(self, *a): pass


ThreadingHTTPServer(("127.0.0.1", 8099), H).serve_forever()
