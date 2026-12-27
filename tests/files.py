"""A quiet web server for the test pages. It answers `Range`, without which no browser can jump in a video."""
import http.server, os, re

class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        wanted = re.fullmatch(r'bytes=(\d+)-(\d*)', self.headers.get('range', '')); path = self.translate_path(self.path)
        if not wanted or not os.path.isfile(path): return super().do_GET()
        size = os.path.getsize(path); start = int(wanted[1]); end = min(int(wanted[2] or size), size - 1)
        if start > end: self.send_response(416); self.send_header('content-length', '0'); self.end_headers(); return
        self.send_response(206); self.send_header('content-type', self.guess_type(path)); self.send_header('accept-ranges', 'bytes')
        self.send_header('content-range', f'bytes {start}-{end}/{size}'); self.send_header('content-length', str(end - start + 1)); self.end_headers()
        with open(path, 'rb') as f: f.seek(start); self.wfile.write(f.read(end - start + 1))
