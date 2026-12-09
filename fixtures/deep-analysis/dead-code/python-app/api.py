from fastapi import FastAPI
from ports import ConsoleGreeter

app = FastAPI()


@app.get("/orders")
def list_orders():
    greeter = ConsoleGreeter("orders")
    return _active_helper(greeter)


def _active_helper(greeter):
    return greeter


def _dead_route_helper():
    return "never called"


def exported_standalone():
    return "public api"
