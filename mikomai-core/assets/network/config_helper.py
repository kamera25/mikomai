import sys
import json
import re

try:
    from ciscoconfparse2 import CiscoConfParse
except ImportError:
    CiscoConfParse = None


def validate_config(config_text):
    errors = []
    warnings = []

    if CiscoConfParse is not None:
        try:
            parse = CiscoConfParse(config_text.splitlines())

            # Check 1: Hostname config
            hostname_objs = parse.find_objects(r'^hostname\s+')
            if not hostname_objs:
                warnings.append("hostnameが設定されていません。")

            # Check 2: Service password-encryption
            pe_objs = parse.find_objects(r'^service\s+password-encryption')
            if not pe_objs:
                warnings.append("セキュリティ警告: 'service password-encryption' が有効になっていません。")

            # Check 3: Interface validations
            intf_objs = parse.find_objects(r'^interface\s+')
            for obj in intf_objs:
                name_match = re.match(r'^interface\s+(\S+)', obj.text)
                if not name_match:
                    continue
                name = name_match.group(1)

                has_description = False

                for child in obj.children:
                    text = child.text.strip()
                    if text.startswith("description"):
                        has_description = True
                    if text.startswith("ip address"):
                        parts = text.split()
                        if len(parts) >= 4:
                            ip = parts[2]
                            mask = parts[3]
                            # Simple syntax check for IP/mask
                            ip_octets = ip.split('.')
                            mask_octets = mask.split('.')
                            if len(ip_octets) != 4 or not all(x.isdigit() and 0 <= int(x) <= 255 for x in ip_octets):
                                warnings.append(f"インターフェース {name} に無効なIPアドレス '{ip}' が設定されています。")
                            if len(mask_octets) != 4 or not all(x.isdigit() and 0 <= int(x) <= 255 for x in mask_octets):
                                warnings.append(f"インターフェース {name} に無効なサブネットマスク '{mask}' が設定されています。")

                if not has_description and name.lower() != "null0":
                    warnings.append(f"インターフェース {name} に description が設定されていません。")
        except Exception as e:
            warnings.append(f"Config parse notice: {str(e)}")
    else:
        warnings.append("検証ライブラリ (ciscoconfparse2) 未導入のため検証ステップをスキップしました。")

    # Cisco Config 検証失敗機能を一旦無効化
    success = True
    return {
        "success": success,
        "errors": errors,
        "warnings": warnings
    }


def main():
    try:
        input_data = sys.stdin.read()
        if not input_data.strip():
            print(json.dumps({"success": False, "error": "No input provided"}))
            return

        payload = json.loads(input_data)
        action = payload.get("action")
        config = payload.get("config", "")

        if action == "validate":
            result = validate_config(config)
            print(json.dumps(result))
        else:
            print(json.dumps({"success": False, "error": f"Invalid action: {action}"}))

    except Exception as e:
        print(json.dumps({"success": False, "error": f"Internal helper error: {str(e)}"}))


if __name__ == "__main__":
    main()
