#!/usr/bin/env python3
"""Versioned, persistent stdin/stdout Netmiko worker with TTL session pooling.

Never accept credentials via argv/env. Topology SVG rendering is now handled
natively in Rust (`mikomai-topology`) — this worker is focused purely on device
transport (SSH / Telnet / Serial) and Jinja2 config conversion helpers.
"""
import contextlib
import hashlib
import io
import json
import platform
import queue
import sys
import threading
import time
from pathlib import Path

VERSION = 1
ROOT = Path(getattr(sys, '_MEIPASS', Path(__file__).resolve().parents[2] / 'mikomai-core' / 'assets'))
if str(ROOT / 'network') not in sys.path:
    sys.path.insert(0, str(ROOT / 'network'))
requests = queue.Queue()
cancelled = set()
output_lock = threading.Lock()


class WorkerError(Exception):
    """Safe, credential-free worker diagnostic error."""

    def __init__(self, code, reason, safe_message):
        super().__init__(safe_message)
        self.code = code
        self.reason = reason
        self.safe_message = safe_message


class SessionPool:
    """Thread-safe TTL session pool keyed by endpoint + credential digest.

    Reusing SSH/Telnet/Serial sessions across consecutive read-only `show`
    commands avoids repeated TCP/SSH handshake overhead while guaranteeing
    prompt eviction on idle timeout, capacity limits, or transport errors.
    """

    def __init__(self, idle_ttl_seconds=120.0, max_sessions=16, clock=time.monotonic):
        self._idle_ttl = float(idle_ttl_seconds)
        self._max_sessions = int(max_sessions)
        self._clock = clock
        self._lock = threading.Lock()
        self._entries = {}  # key -> (net, last_used)

    @staticmethod
    def key_for(connection, transport):
        digest_src = '\x00'.join([
            str(connection.get('password', '')),
            str(connection.get('secret', '')),
        ]).encode('utf-8', errors='ignore')
        cred_hash = hashlib.sha256(digest_src).hexdigest()[:16]
        return (
            transport,
            connection.get('device_type', ''),
            connection.get('host') or str(connection.get('serial_settings', {}).get('port', '')),
            connection.get('port', 0),
            connection.get('username', ''),
            cred_hash,
        )

    def _safe_disconnect(self, net):
        try:
            net.disconnect()
        except Exception:
            pass

    def evict_expired(self):
        now = self._clock()
        stale = []
        with self._lock:
            for key, (net, last_used) in list(self._entries.items()):
                if now - last_used > self._idle_ttl:
                    stale.append(net)
                    del self._entries[key]
        for net in stale:
            self._safe_disconnect(net)

    def checkout(self, key):
        self.evict_expired()
        with self._lock:
            entry = self._entries.pop(key, None)
            if entry is None:
                return None
            return entry[0]

    def checkin(self, key, net):
        now = self._clock()
        evicted = None
        with self._lock:
            old = self._entries.pop(key, None)
            if old is not None:
                evicted = old[0]
            if len(self._entries) >= self._max_sessions:
                oldest_key = min(self._entries, key=lambda k: self._entries[k][1])
                evicted = evicted or self._entries.pop(oldest_key)[0]
            self._entries[key] = (net, now)
        if evicted is not None and evicted is not net:
            self._safe_disconnect(evicted)

    def close_all(self):
        with self._lock:
            nets = [net for net, _ in self._entries.values()]
            self._entries.clear()
        for net in nets:
            self._safe_disconnect(net)


SESSION_POOL = SessionPool()


def platform_worker_name(platform_name=None, machine=None):
    plat = (platform_name or sys.platform).lower()
    raw_arch = (machine or platform.machine() or '').lower()
    arch = 'arm64' if raw_arch in ('arm64', 'aarch64') else 'x64'
    if plat == 'win32':
        return f'mikomai-device-worker-windows-{arch}.exe'
    if plat == 'darwin':
        return f'mikomai-device-worker-macos-{arch}'
    if plat.startswith('linux'):
        return f'mikomai-device-worker-linux-{arch}'
    return f'mikomai-device-worker-{plat}-{arch}'


def emit(message):
    with output_lock:
        sys.__stdout__.write(json.dumps(message, ensure_ascii=False) + '\n')
        sys.__stdout__.flush()


def classify_connection_error(error, transport):
    name = type(error).__name__
    if name in ('NetmikoAuthenticationException', 'AuthenticationException'):
        return 'auth_failed'
    if name in ('NetmikoTimeoutException', 'ReadTimeout', 'TimeoutError', 'timeout'):
        return 'timeout'
    if name == 'ConnectionRefusedError':
        return 'connection_refused'
    if name == 'gaierror':
        return 'dns_failed'
    if name in ('BadHostKeyException', 'SSHException'):
        return 'ssh_error'
    if name == 'ValueError':
        return 'unsupported_device_type'
    if name == 'ReadException':
        return 'login_failed'
    if transport == 'serial' and name in ('FileNotFoundError', 'PermissionError', 'SerialException', 'OSError'):
        return 'serial_error'
    if isinstance(error, OSError):
        return 'network_error'
    return 'connect_failed'


def build_error_response(req_id, error, op=None):
    if isinstance(error, WorkerError):
        error_code = error.code
        reason = error.reason
        safe_message = error.safe_message
    else:
        error_code = type(error).__name__
        reason = classify_connection_error(error, '')
        safe_message = 'Worker operation failed'
    return {
        'version': VERSION,
        'id': req_id,
        'status': 'failed',
        'error': safe_message,
        'error_code': error_code,
        'reason': reason,
        'payload': {
            'success': False,
            'error': safe_message,
            'error_code': error_code,
            'reason': reason,
            'op': op,
        },
    }


def _disconnect_quietly(net):
    if net is not None:
        try:
            net.disconnect()
        except Exception:
            pass


def execute(req):
    op = req.get('op')
    if op == 'dry_run':
        commands = req.get('commands', [])
        results = [{'command': c, 'ok': bool(c.strip()) and '\n' not in c and '\r' not in c and '\x00' not in c} for c in commands]
        return {'results': results, 'success': bool(results) and all(r['ok'] for r in results)}
    if op in ('config_validate', 'config_convert'):
        from config_helper import validate_config, convert_config
        if op == 'config_validate':
            return validate_config(req.get('config', ''))
        return convert_config(req.get('config', ''), req.get('target_vendor', 'juniper'), ROOT / 'templates')
    if op == 'nwdiag_render':
        raise WorkerError(
            'NotImplementedError',
            'moved_to_rust',
            'Topology SVG rendering is now handled natively by mikomai-topology in Rust',
        )
    if op not in ('show', 'config', 'console', 'test_connection'):
        raise WorkerError('ValueError', 'unknown_operation', 'Unknown worker operation')
    import netmiko_patches
    netmiko_patches.apply_patches()
    import netmiko.base_connection
    import stat
    if not getattr(netmiko.base_connection, '_mikomai_serial_paths', False):
        original_port = netmiko.base_connection.check_serial_port

        def resolve_port(name):
            path = Path(name)
            if path.is_absolute() and str(path).startswith('/dev/') and '..' not in path.parts and stat.S_ISCHR(path.stat().st_mode):
                return str(path)
            return original_port(name)

        netmiko.base_connection.check_serial_port = resolve_port
        netmiko.base_connection._mikomai_serial_paths = True
    from netmiko import ConnectHandler
    credentials = req.get('credentials', {})
    transport = req['transport']
    driver = req['device_type']
    if transport == 'telnet' and not driver.endswith('_telnet'):
        driver = driver.removesuffix('_ssh') + '_telnet'
    if transport == 'serial' and not driver.endswith('_serial'):
        driver = driver.removesuffix('_ssh') + '_serial'
    connection = {
        'device_type': driver,
        'username': req.get('username', ''),
        'password': credentials.get('password', ''),
        'secret': credentials.get('enablePassword', ''),
        'timeout': req['timeout'],
        'conn_timeout': req['timeout'],
        'auth_timeout': req['timeout'],
    }
    if transport == 'serial':
        connection['serial_settings'] = {'port': req['host'], 'baudrate': req.get('baud_rate', 9600)}
    else:
        connection.update(host=req['host'], port=req.get('port', 23 if transport == 'telnet' else 22))
    with contextlib.redirect_stdout(io.StringIO()):
        if op == 'test_connection':
            net = None
            try:
                net = ConnectHandler(**connection)
                if req['id'] in cancelled:
                    raise WorkerError('CancelledError', 'cancelled', 'Cancelled before completing login test')
                try:
                    prompt = net.find_prompt()
                except Exception as error:
                    return {
                        'success': False,
                        'stage': 'login',
                        'error_code': type(error).__name__,
                        'reason': classify_connection_error(error, transport),
                        'transport': transport,
                    }
                enable_checked = False
                if connection['secret']:
                    if req['id'] in cancelled:
                        raise WorkerError('CancelledError', 'cancelled', 'Cancelled before enable check')
                    try:
                        net.enable()
                        enable_checked = True
                    except Exception as error:
                        return {
                            'success': False,
                            'stage': 'enable',
                            'error_code': type(error).__name__,
                            'reason': 'enable_failed',
                            'transport': transport,
                        }
                return {
                    'success': True,
                    'transport': transport,
                    'enable_checked': enable_checked,
                    'prompt_detected': bool(prompt and str(prompt).strip()),
                }
            except Exception as error:
                if req['id'] in cancelled:
                    raise
                return {
                    'success': False,
                    'stage': 'connect',
                    'error_code': type(error).__name__,
                    'reason': classify_connection_error(error, transport),
                    'transport': transport,
                }
            finally:
                _disconnect_quietly(net)

        if op == 'show':
            pool_key = SessionPool.key_for(connection, transport)
            net = SESSION_POOL.checkout(pool_key)
            reused = net is not None
            try:
                if net is None:
                    net = ConnectHandler(**connection)
                if req['id'] in cancelled:
                    _disconnect_quietly(net)
                    raise WorkerError('CancelledError', 'cancelled', 'Cancelled before sending')
                try:
                    texts = [net.send_command(c, read_timeout=req['timeout'], cmd_verify=False) for c in req['commands']]
                except Exception:
                    _disconnect_quietly(net)
                    if not reused:
                        raise
                    # One clean reconnect when a pooled read-only session went stale.
                    net = ConnectHandler(**connection)
                    texts = [net.send_command(c, read_timeout=req['timeout'], cmd_verify=False) for c in req['commands']]
                SESSION_POOL.checkin(pool_key, net)
                return {'success': True, 'output': '\n'.join(texts)}
            except Exception:
                _disconnect_quietly(net)
                raise

        # Mutating operations (`config` / `console`) always use a dedicated fresh session.
        net = ConnectHandler(**connection)
        try:
            if req['id'] in cancelled:
                raise WorkerError('CancelledError', 'cancelled', 'Cancelled before sending')
            if connection['secret']:
                net.enable()
            with contextlib.redirect_stdout(sys.__stdout__):
                emit({'version': VERSION, 'id': req['id'], 'phase': 'sending'})
            if op == 'console':
                text = net.send_command_timing(req['message'], read_timeout=req['timeout'])
            else:
                text = net.send_config_set(req['commands'], read_timeout=req['timeout'], cmd_verify=False)
            return {'success': True, 'output': text}
        finally:
            _disconnect_quietly(net)


def run():
    try:
        while True:
            req = requests.get()
            if req is None:
                return
            req_id = req.get('id', '')
            op = req.get('op')
            response = {'version': VERSION, 'id': req_id, 'status': 'failed'}
            try:
                if req.get('version') != VERSION or not req_id:
                    raise WorkerError('ValueError', 'invalid_protocol', 'Invalid protocol version/id')
                if not isinstance(req.get('timeout'), (int, float)) or not 0 < req['timeout'] <= 300:
                    raise WorkerError('ValueError', 'invalid_timeout', 'Invalid timeout')
                if req_id in cancelled:
                    response['status'] = 'cancelled'
                else:
                    with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
                        payload = execute(req)
                    response.update(status='completed' if payload.get('success', True) else 'failed', payload=payload)
            except Exception as error:
                response = build_error_response(req_id, error, op)
            finally:
                cancelled.discard(req_id)
                req.clear()
            emit(response)
    finally:
        SESSION_POOL.close_all()


if __name__ == '__main__':
    thread = threading.Thread(target=run, daemon=True)
    thread.start()
    for line in sys.stdin:
        try:
            request = json.loads(line)
            if request.get('op') == 'cancel' and request.get('version') == VERSION:
                cancelled.add(request.get('id'))
            else:
                requests.put(request)
        except (ValueError, TypeError):
            emit(build_error_response('', WorkerError('ValueError', 'invalid_json', 'Invalid JSON request')))
    requests.put(None)
    thread.join()
