def receive(stream, length, path):
    with path.open("wb") as target:
        while length > 0:
            chunk = stream.read(min(length, 65536))
            if not chunk:
                raise ValueError("Der Upload ist unvollständig. Bitte erneut versuchen.")
            target.write(chunk)
            length -= len(chunk)
