<?php

namespace App\Livewire;

use Doctrine\ORM\Mapping as ORM;
use Livewire\Component;
use Symfony\Component\Form\AbstractType;

class Table extends Component
{
    protected $table = 'not_a_table';
    protected $fillable = ['x'];
}

class OrderType extends AbstractType
{
    public $table = 'also_not';
}

class OrderDto
{
    public $table = 'dto_table';
}

// class Fake extends Model { protected $table = 'in_comment'; }
$text = <<<'TXT'
#[ORM\Entity]
#[ORM\Table(name: 'in_heredoc')]
class Quoted {}
TXT;
