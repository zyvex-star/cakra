from dataclasses import dataclass, field


@dataclass
class Reply:
    text: str = ""
    tool_calls: list = field(default_factory=list)  # [{id, name, input}]
    blocks: list = field(default_factory=list)  # blok asisten (format Anthropic) untuk riwayat
