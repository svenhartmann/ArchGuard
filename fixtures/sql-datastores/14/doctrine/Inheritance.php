<?php

use Doctrine\ORM\Mapping as ORM;

#[ORM\Entity]
#[ORM\Table(name: 'person')]
#[ORM\InheritanceType('SINGLE_TABLE')]
class Person
{
}

#[ORM\Entity]
class Employee extends Person
{
}
