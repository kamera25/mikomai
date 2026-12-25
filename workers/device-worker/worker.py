#!/usr/bin/env python3
"""Versioned, persistent stdin/stdout worker. Never accept credentials via argv/env."""
import contextlib
import io
import json
import platform
import queue
import sys
import threading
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
        # Exceptions from network/library layers can contain credentials or command contents.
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
        import tempfile
        import nwdiag_wrapper
        nwdiag_wrapper.apply_compat_patches()
        from blockdiag.utils import bootstrap
        from types import SimpleNamespace
        from nwdiag import parser, builder, drawer
        tree = parser.parse_string(req['schema'])
        diagram = builder.ScreenNodeBuilder.build(tree)
        font = ROOT / 'fonts' / 'NotoSansJP-Regular.ttf'
        if not font.is_file():
            raise WorkerError('RuntimeError', 'missing_asset', 'Bundled Japanese font is missing')
        with tempfile.TemporaryDirectory() as directory:
            target = Path(directory) / 'network.svg'
            image = drawer.DiagramDraw('SVG', diagram, filename=str(target), fontmap=bootstrap.create_fontmap(SimpleNamespace(fontmap=None, font=[str(font)])))
            image.draw()
            image.save()
            svg = target.read_text()
            # SVG embeds only the glyphs it uses, so rendering needs no OS font.
            import base64
            from fontTools import subset
            from fontTools.ttLib import TTFont
            from xml.etree import ElementTree
            text = ''.join(ElementTree.fromstring(svg).itertext())
            subset_font = TTFont(font)
            subsetter = subset.Subsetter()
            subsetter.populate(text=text)
            subsetter.subset(subset_font)
            buffer = io.BytesIO()
            subset_font.save(buffer)
            subset_font.close()
            encoded = base64.b64encode(buffer.getvalue()).decode('ascii')
            style = '<style>@font-face{font-family:MikomaiDiagram;src:url(data:font/ttf;base64,' + encoded + ')}text{font-family:MikomaiDiagram!important}</style>'
            start = svg.index('>', svg.index('<svg')) + 1
            svg = svg[:start] + style + svg[start:]
            if len(svg.encode()) > 4 * 1024 * 1024:
                raise WorkerError('RuntimeError', 'diagram_too_large', 'Diagram exceeds 4 MiB')
            return {'success': True, 'svg': svg}
    if op not in ('show', 'config', 'console', 'test_connection'):
        raise WorkerError('ValueError', 'unknown_operation', 'Unknown worker operation')
    import netmiko_patches
    netmiko_patches.apply_patches()
    import netmiko.base_connection
    import stat
    # Explicit Unix character-device paths include PTYs and valid ports that
    # pySerial discovery does not enumerate. Keep the normal name resolver.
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
    connection = {'device_type': driver, 'username': req.get('username', ''),
                  'password': credentials.get('password', ''), 'secret': credentials.get('enablePassword', ''),
                  'timeout': req['timeout'], 'conn_timeout': req['timeout'], 'auth_timeout': req['timeout']}
    if transport == 'serial':
        connection['serial_settings'] = {'port': req['host'], 'baudrate': req.get('baud_rate', 9600)}
    else:
        connection.update(host=req['host'], port=req.get('port', 23 if transport == 'telnet' else 22))
    # Library prints go to an in-memory sink, never the protocol stdout.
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
                if net is not None:
                    try:
                        net.disconnect()
                    except Exception:
                        pass
        net = ConnectHandler(**connection)
        try:
            if req['id'] in cancelled:
                raise WorkerError('CancelledError', 'cancelled', 'Cancelled before sending')
            if op == 'show':
                texts = [net.send_command(c, read_timeout=req['timeout'], cmd_verify=False) for c in req['commands']]
                return {'success': True, 'output': '\n'.join(texts)}
            if connection['secret']:
                net.enable()
            # Emit on the real protocol stream before the first mutating call.
            with contextlib.redirect_stdout(sys.__stdout__):
                emit({'version': VERSION, 'id': req['id'], 'phase': 'sending'})
            if op == 'console':
                text = net.send_command_timing(req['message'], read_timeout=req['timeout'])
            else:
                text = net.send_config_set(req['commands'], read_timeout=req['timeout'], cmd_verify=False)
            return {'success': True, 'output': text}
        finally:
            try:
                net.disconnect()
            except Exception:
                pass


def run():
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
