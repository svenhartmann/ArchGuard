from django.db import models


class TimeStamped(models.Model):
    created = models.DateTimeField()

    class Meta:
        abstract = True


class Order(TimeStamped):
    """class Ghost(models.Model): db_table = "ghost" """

    # class Commented(models.Model):
    customer = models.ForeignKey("Customer", on_delete=models.CASCADE)
    tags = models.ManyToManyField(
        "Tag",
        db_table="order_tag_links",
    )

    class Meta:
        db_table = (
            "sales_orders"
        )
        ordering = ["created"]


class Customer(models.Model):
    name: str = models.CharField(max_length=10)


class LegacyView(models.Model):
    class Meta:
        managed = False
        db_table: str = "legacy_view"


class OrderProxy(Order):
    class Meta:
        proxy = True


class Invoice(Order):
    pass
