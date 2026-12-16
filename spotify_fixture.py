import io
import json


def embed(**entity):
    payload = {"props": {"pageProps": {"state": {"data": {"entity": entity}}}}}
    return io.BytesIO(
        f'<script id="__NEXT_DATA__">{json.dumps(payload)}</script>'.encode()
    )
