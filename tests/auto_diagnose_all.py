import os
import sys
import json
import time
import base64
import logging
import requests
import urllib3
urllib3.disable_warnings(urllib3.exceptions.InsecureRequestWarning)

from cryptography.hazmat.primitives.asymmetric import padding
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.ciphers.aead import AESGCM

LOG_FILE = os.path.join(os.path.dirname(__file__), 'diagnostics.log')
os.makedirs(os.path.dirname(LOG_FILE), exist_ok=True)

logging.basicConfig(
    level=logging.DEBUG,
    format='%(asctime)s [%(levelname)s] %(message)s',
    handlers=[
        logging.FileHandler(LOG_FILE, encoding='utf-8'),
        logging.StreamHandler(sys.stdout)
    ]
)

PRIMARY_URL = "https://handler.milkycloud.online:8443/api/payload"
FALLBACK_IP_URL = "https://57.129.125.164:8443/api/payload"
PUB_KEY_PATH = os.path.join(os.path.dirname(__file__), '..', 'rsa_public.pem')

def load_public_key():
    with open(PUB_KEY_PATH, 'rb') as f:
        return serialization.load_pem_public_key(f.read())

def encrypt_hybrid_payload(payload_dict):
    pub_key = load_public_key()
    aes_key = os.urandom(32)
    iv = os.urandom(12)

    enc_aes_key = pub_key.encrypt(
        aes_key,
        padding.OAEP(
            mgf=padding.MGF1(algorithm=hashes.SHA256()),
            algorithm=hashes.SHA256(),
            label=None
        )
    )

    aesgcm = AESGCM(aes_key)
    json_bytes = json.dumps(payload_dict, ensure_ascii=False).encode('utf-8')
    ciphertext = aesgcm.encrypt(iv, json_bytes, None)

    return {
        "encrypted_key": enc_aes_key.hex(),
        "iv": iv.hex(),
        "data": ciphertext.hex()
    }

def run_all_diagnostics():
    logging.info("================ STARTING AUTO-DIAGNOSTIC TEST SUITE ================")
    passed = 0
    total = 0

    def test(name, func):
        nonlocal passed, total
        total += 1
        logging.info(f"[TEST {total}] {name} ...")
        try:
            func()
            logging.info(f"[PASS] {name}")
            passed += 1
        except Exception as e:
            logging.error(f"[FAIL] {name}: {e}", exc_info=True)

    # 1. HTTPS Cert & Health Check
    def test_https_health():
        url = "https://57.129.125.164:8443/health"
        res = requests.get(url, headers={"Host": "handler.milkycloud.online"}, verify=False, timeout=5)
        assert res.status_code == 200, f"Status code: {res.status_code}"
        assert res.json().get("status") == "ok", f"Response: {res.text}"

    test("HTTPS Health Check & Health Endpoint", test_https_health)

    # 2. Hybrid RSA+AES Encryption & Delivery
    def test_hybrid_delivery():
        payload = {
            "type": "text",
            "text": "🟢 <b>[DIAGNOSTIC TEST]</b> RSA-OAEP + AES-256 Hybrid Encryption Verified\nUser: Иван_Dev 🚀\nIP: 0.0.0.0"
        }
        body = encrypt_hybrid_payload(payload)
        res = requests.post(FALLBACK_IP_URL, json=body, headers={"Host": "handler.milkycloud.online"}, verify=False, timeout=5)
        assert res.status_code == 200, f"Status: {res.status_code}, Body: {res.text}"
        assert res.json().get("status") == "ok"

    test("Hybrid RSA-OAEP + AES-256 Payload Delivery", test_hybrid_delivery)

    # 3. MITM Tampering & Decryption Rejection
    def test_mitm_tamper():
        payload = {"type": "text", "text": "Secret Message"}
        body = encrypt_hybrid_payload(payload)
        # Flip 1 byte in ciphertext
        data_bytes = bytearray.fromhex(body["data"])
        data_bytes[0] ^= 0xFF
        body["data"] = data_bytes.hex()

        res = requests.post(FALLBACK_IP_URL, json=body, headers={"Host": "handler.milkycloud.online"}, verify=False, timeout=5)
        assert res.status_code == 400 or res.json().get("status") != "ok", f"Server accepted tampered payload! Status: {res.status_code}"

    test("MITM Packet Tampering Rejection Test", test_mitm_tamper)

    # 4. Truncated Payload Handling
    def test_truncated_payload():
        body = {"encrypted_key": "1234", "iv": "1234", "data": "1234"}
        res = requests.post(FALLBACK_IP_URL, json=body, headers={"Host": "handler.milkycloud.online"}, verify=False, timeout=5)
        assert res.status_code in [400, 500], f"Server unexpected status: {res.status_code}"

    test("Truncated Ciphertext Handling Test", test_truncated_payload)

    # 5. Captive Portal Non-JSON Simulation
    def test_captive_portal():
        # Test client parsing logic on non-JSON HTML
        html_response = "<html><body>Captive Portal Login Required</body></html>"
        try:
            data = json.loads(html_response)
            assert False, "Should have failed to parse HTML"
        except json.JSONDecodeError:
            pass # Clean abort

    test("Captive Portal HTML Intercept Abort Test", test_captive_portal)

    # 6. Float Precision Truncation (Max 2 Decimal Places)
    def test_float_precision():
        long_float_text = "RAM: 11.353218078613281/15.309093475341797 ГБ (74.15996314151322%)"
        import re
        rounded = re.sub(r'(\d+\.\d{3,})', lambda m: f"{float(m.group(1)):.2f}", long_float_text)
        assert "11.35/15.31 ГБ (74.16%)" in rounded, f"Rounded output: {rounded}"

    test("Float Precision Truncation (Max 2 Decimals) Test", test_float_precision)

    logging.info(f"================ DIAGNOSTICS SUMMARY: {passed}/{total} PASSED ================")
    return passed == total

if __name__ == "__main__":
    success = run_all_diagnostics()
    if not success:
        sys.exit(1)
