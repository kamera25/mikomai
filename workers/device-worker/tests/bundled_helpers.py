"""Verify helpers through the distributable worker, without an installed runtime."""
import json
import os
import platform
import subprocess
import sys
from pathlib import Path


def default_worker_name():
    arch = 'arm64' if platform.machine().lower() in ('arm64', 'aarch64') else 'x64'
    if sys.platform == 'win32':
        return f'mikomai-device-worker-windows-{arch}.exe'
    if sys.platform == 'darwin':
        return f'mikomai-device-worker-macos-{arch}'
    if sys.platform.startswith('linux'):
        return f'mikomai-device-worker-linux-{arch}'
    return f'mikomai-device-worker-{sys.platform}-{arch}'


ROOT = Path(__file__).resolve().parents[3]
DEFAULT_WORKER = default_worker_name()
WORKER = os.environ.get('MIKOMAI_DEVICE_WORKER', str(ROOT / 'target/debug' / DEFAULT_WORKER))
CONFIG = 'hostname fixture\ninterface GigabitEthernet0/1\n description test\n'
requests = [
    dict(op='config_validate', config=CONFIG),
    dict(op='config_convert', config=CONFIG, target_vendor='juniper'),
    dict(op='nwdiag_render', schema='nwdiag { network "検証ネットワーク" { a [label="ルータ"]; } }'),
]
worker = subprocess.Popen([WORKER], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
try:
    for index, request in enumerate(requests):
        request.update(version=1, id=str(index), timeout=30)
        worker.stdin.write(json.dumps(request) + '\n')
        worker.stdin.flush()
        result = json.loads(worker.stdout.readline())
        assert result['status'] == 'completed', result
        assert result['version'] == 1 and result['id'] == str(index)
        if request['op'] == 'nwdiag_render':
            svg = result['payload']['svg']
            assert 'data:font/ttf;base64,' in svg and 'ルータ' in svg
        print('PASS bundled worker ' + request['op'])
finally:
    worker.terminate()
    worker.wait(timeout=10)
