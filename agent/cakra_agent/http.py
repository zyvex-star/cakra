"""HTTP JSON minimal berbasis stdlib (tanpa dependensi pihak ketiga)."""
import json
import urllib.error
import urllib.request


def request(method: str, url: str, headers: dict = None, body: dict = None, timeout: int = 300):
    """Return (status, text). Error jaringan -> RuntimeError berpesan jelas."""
    data = json.dumps(body).encode("utf-8") if body is not None else None
    hdrs = {"content-type": "application/json", "user-agent": "cakra", **(headers or {})}
    req = urllib.request.Request(url, data=data, method=method, headers=hdrs)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")
    except urllib.error.URLError as e:
        raise RuntimeError(f"gagal terhubung ke {url}: {e.reason}") from None
    except TimeoutError:
        raise RuntimeError(f"timeout menghubungi {url}") from None
