from abc import ABC, abstractmethod


class Greeter(ABC):
    @abstractmethod
    def greet(self):
        pass


class ConsoleGreeter(Greeter):
    def __init__(self, prefix):
        self.prefix = prefix

    def greet(self):
        return self._used_format()

    def _used_format(self):
        return f"{self.prefix}: hello"

    def _orphan_format(self):
        return f"{self.prefix}: unused"


class _UnusedInternalCache:
    def _purge(self):
        return 0


class ExportedUtility:
    def public_api(self):
        return "ready"
