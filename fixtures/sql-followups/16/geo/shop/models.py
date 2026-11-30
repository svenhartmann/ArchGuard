from django.contrib.gis.db import models


class Store(models.Model):
    location = models.PointField()
