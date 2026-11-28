from core.base import BaseModel
from django.db import models


class Order(BaseModel):
    total = models.IntegerField()
