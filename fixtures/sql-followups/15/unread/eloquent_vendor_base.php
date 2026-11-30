<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Relations\MorphPivot;

class Tagging extends MorphPivot
{
    protected $table = 'taggings';
}
