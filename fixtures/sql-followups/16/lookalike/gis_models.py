from gis import models


class Store(models.Model):
    location = models.PointField()
