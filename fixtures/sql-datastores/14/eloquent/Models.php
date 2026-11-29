<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Foundation\Auth\User as Authenticatable;

class Flight extends Model
{
    protected $table = 'my_flights';
}

class Airline extends Model
{
    protected string $table = "airlines";
}

class Gate extends Flight
{
}

abstract class BaseModel extends Model
{
}

class Member extends Authenticatable
{
    public $table =
        'members';
}

class Part extends \Illuminate\Database\Eloquent\Model
{
    protected $table = 'parts';

    public function scope($table)
    {
        $table = 'not_a_table';
    }
}
