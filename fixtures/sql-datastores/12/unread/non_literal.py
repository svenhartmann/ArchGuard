from django.db import models

TABLE = "orders"


class Order(models.Model):
    class Meta:
        db_table = TABLE
