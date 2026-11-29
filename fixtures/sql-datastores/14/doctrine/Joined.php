<?php

use Doctrine\ORM\Mapping as ORM;

#[ORM\Entity]
#[ORM\Table(name: 'vehicle')]
#[ORM\InheritanceType('JOINED')]
class Vehicle
{
}

#[ORM\Entity]
#[ORM\Table(name: 'car')]
class Car extends Vehicle
{
}

#[ORM\Entity]
class Truck extends Vehicle
{
}
