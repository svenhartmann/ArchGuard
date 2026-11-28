<?php

declare(strict_types=1);

namespace App\Entity;

use Doctrine\ORM\Mapping as ORM;

#[ORM\Entity(repositoryClass: OrderRepository::class)]
#[ORM\Table(name: 'Orders', schema: 'Shop')]
class Order
{
    #[ORM\Id]
    private int $id;
}

#[ORM\Entity, ORM\Table(
    schema: "billing",
    name: "invoices",
)]
final class Invoice
{
}

#[ORM\Entity]
#[ORM\Table(name: '`user`')]
class Account
{
}

#[ORM\MappedSuperclass]
abstract class BaseEntity
{
}

#[ORM\Embeddable]
class Money
{
}

class OrderDto
{
    public function __construct(public int $id)
    {
    }
}
