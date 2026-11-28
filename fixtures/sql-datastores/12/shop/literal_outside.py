from django.db import models


class Anywhere(models.Model):
    class Meta:
        db_table = "out_of_tree"
