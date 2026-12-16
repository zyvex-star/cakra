def make(params: dict):
    """Bangun provider dari parameter `provider.set` yang dikirim Rust."""
    kind = params.get("kind", "mock")
    model = params.get("model", "")
    base = params.get("base_url", "")
    key = params.get("api_key", "")
    name = params.get("id", kind)
    if kind == "anthropic":
        from .anthropic_p import Anthropic

        if not key:
            raise ValueError("API key Anthropic kosong: /connect untuk mengisi")
        return Anthropic(model, base, key, name)
    if kind == "openai":
        from .openai_p import OpenAICompat

        return OpenAICompat(model, base, key, name)
    from .mock import Mock

    return Mock()
