from django import forms
from django.contrib import admin
from django.db import models
from rest_framework import serializers
from dataclasses import dataclass
from pydantic import BaseModel
from sqlalchemy.orm import DeclarativeBase

# class Fake(models.Model):
DOC = """
class Fake2(models.Model):
    class Meta:
        db_table = "fake2"
"""


class OrderForm(forms.ModelForm):
    class Meta:
        model = Order
        fields = "__all__"


class OrderSerializer(serializers.ModelSerializer):
    class Meta:
        model = Order


class OrderAdmin(admin.ModelAdmin):
    list_display = ("a",)


@dataclass
class Plain:
    db_table: str = "plain"


class Item(BaseModel):
    x: int = 1


class Sa(DeclarativeBase):
    __tablename__ = "sa"
