<?php

namespace App\Entity;

use Doctrine\ORM\Mapping as ORM;

/**
 * A customer; we don't know more.
 *
 * @ORM\Entity(repositoryClass="App\Repository\CustomerRepository")
 * @ORM\Table(
 *     name="Customers",
 *     schema="crm",
 *     indexes={@ORM\Index(name="name_idx", columns={"name"})}
 * )
 */
class Customer
{
}

/** @ORM\Entity @ORM\Table(name="tags") */
class Tag
{
}

/**
 * @ORM\Entity
 * @ORM\Table(indexes={@ORM\Index(name="idx_a", columns={"x"})}, name="right_doc")
 */
class IndexedDoc
{
}
