"""Exercise the compiled monitor against a local HTTPS RouterOS fixture."""
import json
import os
from pathlib import Path
import ssl
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.request import Request, urlopen


class Router(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.headers.get("Authorization") != "Basic dGVzdDp0ZXN0":
            self.send_error(401)
            return
        data = []
        if self.path == "/rest/system/resource":
            data = [{"version": "7.19", "board-name": "Fixture"}]
        elif self.path.startswith("/rest/interface?"):
            data = [{"name": "ether1", "rx-byte": "100", "tx-byte": "200"}]
        elif self.path.startswith("/rest/ip/firewall/connection?"):
            data = [{"src-address":"10.0.0.2:30000", "dst-address":"203.0.113.1:443",
                     "protocol":"tcp", "orig-rate":"100", "repl-rate":"1200"}]
        self.send_response(200)
        self.send_header("Content-Length", str(len(json.dumps(data).encode())))
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())


def check(folder):
    cert = str(folder / "router.pem")
    key = str(folder / "router.key")
    subprocess.run([
        "openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
        "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1",
        "-addext", "basicConstraints=critical,CA:FALSE", "-out", cert, "-keyout", key,
    ], check=True, stderr=subprocess.PIPE)
    server = ThreadingHTTPServer(("127.0.0.1", 0), Router)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)
    server.socket = context.wrap_socket(server.socket, server_side=True)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    config = folder / "targets.json"
    config.write_text(json.dumps([
        dict(name=name, kind="router", host=f"127.0.0.1:{server.server_port}",
             user=user, wan=wan, flows=name=="valid", password_env="TEST_PASSWORD")
        for name, user, wan in [("valid", "test", "ether1"), ("wan", "test", "ether2"),
                                ("denied", "invalid", "ether1")]
    ]))
    token = os.urandom(24).hex()
    env = dict(PATH=os.environ["PATH"], MT_CONFIG=str(config), MT_CA=cert,
               TEST_PASSWORD="test", MT_KEY=token, MT_BIND="127.0.0.1:0")
    with subprocess.Popen([str(Path("target/debug/mtdash").resolve())], cwd=folder,
                          env=env, stdout=subprocess.PIPE, text=True) as app:
        try:
            url = app.stdout.readline().strip().split()[-1]
            req = Request(url + "/api/dashboard", headers={"Authorization": "Bearer " + token})
            for _ in range(50):
                with urlopen(req, timeout=2) as res:
                    nodes = json.load(res)["nodes"]
                if len(nodes) == 3:
                    break
                time.sleep(.1)
            assert nodes["valid"].get("model") == "Fixture", nodes
            assert nodes["wan"]["issue"] == "wan" and nodes["wan"]["ms"] >= 0
            assert nodes["denied"]["issue"] == "auth" and "ms" not in nodes["denied"]
            req = Request(url + "/api/dashboard?flows=1", headers={"Authorization":"Bearer "+token})
            for _ in range(50):
                with urlopen(req, timeout=2) as res:
                    flows = json.load(res)["flows"]
                if flows:
                    break
                time.sleep(.1)
            assert set(flows) == {"valid"}, flows
            item = flows["valid"]["items"][0]
            assert item["dst"] == "203.0.113.1" and item["back"] == 1200
            print("HTTPS RouterOS fixture passed")
        finally:
            app.terminate()
            server.shutdown()


with tempfile.TemporaryDirectory() as tmp:
    check(Path(tmp))
